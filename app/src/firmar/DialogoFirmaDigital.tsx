// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import * as api from "../api";
import { t } from "../i18n";
import type { Caja, Tam } from "./colocar";
import { lineasApariencia, origenesFirma, rectApariencia, redDeAjustes } from "./digital";
import { funciones } from "../plataforma";

/** La firma colocada que sirve de apariencia visible. */
export interface ColocadaDigital {
  pagina: number;
  caja: Caja;
  firma: string;
  tam: Tam;
}

interface Props {
  colocada: ColocadaDigital | null;
  variasColocadas: boolean;
  /** Campo de firma vacío del PDF bajo la firma colocada (se firma en él). */
  campo: string | null;
  /** Firma; devuelve el texto del error o `null` si salió bien (el diálogo se cierra desde afuera). */
  onFirmar: (origen: api.Origen, apariencia: api.AparienciaUi | null, campo: string | null) => Promise<string | null>;
  onCancelar: () => void;
}

type TipoOrigen = api.Origen["tipo"];
type Apariencia = "invisible" | "visible" | "texto";

const fecha = (iso: string) => iso.slice(0, 10);
const vigente = (i: api.InfoCertificado) => {
  const hoy = new Date().toISOString();
  return i.desde <= hoy && hoy <= i.hasta;
};

function LineaCertificado({ info }: { info: api.InfoCertificado }) {
  return (
    <>
      <p className="certificado-elegido">{t("digital.certificado", { nombre: info.nombre, emisor: info.emisor, hasta: fecha(info.hasta) })}</p>
      {!vigente(info) && (
        <p className="aviso-error" role="alert">
          {t("digital.vencido")}
        </p>
      )}
    </>
  );
}

/** Firmar con certificado: origen de la clave, apariencia y ajustes de red (TSA, LTV). */
export function DialogoFirmaDigital({ colocada, variasColocadas, campo, onFirmar, onCancelar }: Props) {
  const [tipo, setTipo] = useState<TipoOrigen>("p12");
  const [ruta, setRuta] = useState<string | null>(null);
  const [contrasena, setContrasena] = useState("");
  const [infoP12, setInfoP12] = useState<api.InfoCertificado | null>(null);
  const [identidades, setIdentidades] = useState<api.IdentidadLlavero[] | null>(null);
  const [huella, setHuella] = useState<string | null>(null);
  const [bibliotecas, setBibliotecas] = useState<string[]>([]);
  const [modulo, setModulo] = useState("");
  const [pin, setPin] = useState("");
  const [tokens, setTokens] = useState<api.TokenP11[] | null>(null);
  const [ranura, setRanura] = useState<number | null>(null);
  const [certsToken, setCertsToken] = useState<api.CertToken[] | null>(null);
  const [elegidoToken, setElegidoToken] = useState<string | null>(null);
  const [apariencia, setApariencia] = useState<Apariencia>(colocada ? "visible" : "invisible");
  const [ajustes, setAjustes] = useState<api.AjustesFirma | null>(null);
  const [borrador, setBorrador] = useState<api.AjustesFirma>({ tsa: "", ltv: false, pkcs11: "" });
  const [notaAjustes, setNotaAjustes] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ocupado, setOcupado] = useState(false);

  useEffect(() => {
    api.firmaAjustes().then((a) => {
      setAjustes(a);
      setBorrador(a);
      if (a.pkcs11) setModulo(a.pkcs11);
    }).catch(() => setAjustes({ tsa: "", ltv: false, pkcs11: "" }));
  }, []);

  useEffect(() => {
    if (tipo === "llavero" && identidades === null) {
      api.llaveroIdentidades().then(setIdentidades).catch((e) => {
        setIdentidades([]);
        setError(api.mensajeErrorFirma(e, t));
      });
    }
    if (tipo === "token" && !bibliotecas.length) {
      api.pkcs11Bibliotecas().then((b) => {
        setBibliotecas(b);
        setModulo((m) => m || b[0] || "");
      }).catch(() => {});
    }
  }, [tipo, identidades, bibliotecas.length]);

  const elegirArchivo = async () => {
    const r = await open({ multiple: false, filters: [{ name: t("digital.archivoCertificado"), extensions: ["p12", "pfx"] }] });
    if (typeof r === "string") {
      setRuta(r);
      setInfoP12(null);
      setError(null);
    }
  };

  const elegirBiblioteca = async () => {
    const extensiones = funciones().extensionesPkcs11;
    const r = await open({ multiple: false, filters: extensiones ? [{ name: "PKCS#11", extensions: extensiones }] : undefined });
    if (typeof r === "string") {
      setModulo(r);
      setCertsToken(null);
      setTokens(null);
    }
  };

  const abrirP12 = async (): Promise<api.InfoCertificado | null> => {
    if (!ruta) return null;
    try {
      const i = await api.certificadoP12(ruta, contrasena);
      setInfoP12(i);
      setError(null);
      return i;
    } catch (e) {
      setError(api.mensajeErrorFirma(e, t));
      return null;
    }
  };

  const buscarTokens = async () => {
    setOcupado(true);
    try {
      const ts = await api.pkcs11Tokens(modulo);
      setTokens(ts);
      setRanura(ts[0]?.ranura ?? null);
      setCertsToken(null);
      setError(null);
    } catch (e) {
      setError(api.mensajeErrorFirma(e, t));
    } finally {
      setOcupado(false);
    }
  };

  const buscarToken = async () => {
    if (ranura == null) return;
    setOcupado(true);
    try {
      const c = await api.pkcs11Certificados(modulo, ranura, pin);
      setCertsToken(c);
      setElegidoToken(c[0] ? `${c[0].ranura}:${c[0].id}` : null);
      setError(null);
      if (ajustes && ajustes.pkcs11 !== modulo) api.firmaGuardarAjustes({ ...ajustes, pkcs11: modulo }).then(setAjustes).catch(() => {});
    } catch (e) {
      setError(api.mensajeErrorFirma(e, t));
    } finally {
      setOcupado(false);
    }
  };

  const guardarAjustes = async () => {
    try {
      const a = await api.firmaGuardarAjustes(borrador);
      setAjustes(a);
      setBorrador(a);
      setNotaAjustes(t("digital.ajustesGuardados"));
    } catch (e) {
      setNotaAjustes(api.mensajeErrorFirma(e, t));
    }
  };

  const tokenElegido = certsToken?.find((c) => `${c.ranura}:${c.id}` === elegidoToken) ?? null;
  const identidad = identidades?.find((i) => i.huella === huella) ?? null;
  const listo =
    !ocupado &&
    (tipo === "p12" ? !!ruta && contrasena.length > 0 : tipo === "llavero" ? !!identidad : !!tokenElegido && pin.length > 0);

  const firmar = async () => {
    setOcupado(true);
    setError(null);
    let info: api.InfoCertificado | null = null;
    let origen: api.Origen;
    if (tipo === "p12") {
      info = infoP12 ?? (await abrirP12());
      if (!info) return setOcupado(false);
      origen = { tipo: "p12", ruta: ruta!, contrasena };
    } else if (tipo === "llavero") {
      info = identidad!.info;
      origen = { tipo: "llavero", huella: identidad!.huella };
    } else {
      info = tokenElegido!.info;
      origen = { tipo: "token", modulo, ranura: tokenElegido!.ranura, id: tokenElegido!.id, pin };
    }
    let ap: api.AparienciaUi | null = null;
    if (colocada && apariencia !== "invisible") {
      const lineas = lineasApariencia(t("digital.firmadoPor"), info.nombre, new Date());
      ap = { pagina: colocada.pagina, rect: rectApariencia(colocada.caja, colocada.tam, lineas.length), firma: apariencia === "visible" ? colocada.firma : null, lineas };
    }
    const e = await onFirmar(origen, ap, campo);
    if (e) setError(e);
    setOcupado(false);
  };

  const red = ajustes ? redDeAjustes(ajustes) : "ninguna";
  const textoRed = {
    ninguna: t("digital.redNinguna"),
    tsa: t("digital.redTsa", { url: ajustes?.tsa.trim() ?? "" }),
    tsaLtv: t("digital.redTsaLtv", { url: ajustes?.tsa.trim() ?? "" }),
    ltv: t("digital.redLtv"),
  }[red];

  return (
    <div className="fondo-dialogo">
      <form
        className="dialogo dialogo-firma dialogo-digital"
        role="dialog"
        aria-modal="true"
        aria-labelledby="titulo-digital"
        onKeyDown={(e) => e.key === "Escape" && !ocupado && onCancelar()}
        onSubmit={(e) => {
          e.preventDefault();
          if (listo) firmar();
        }}
      >
        <h2 id="titulo-digital">{t("digital.titulo")}</h2>

        <fieldset className="opciones">
          <legend>{t("digital.origen")}</legend>
          {origenesFirma(funciones().llavero).map((o) => (
            <label key={o} className="casilla">
              <input type="radio" name="origen" checked={tipo === o} onChange={() => { setTipo(o); setError(null); }} />
              {t(`digital.origen${o === "p12" ? "P12" : o === "llavero" ? "Llavero" : "Token"}`)}
            </label>
          ))}
        </fieldset>

        {tipo === "p12" && (
          <div className="seccion-origen">
            <div className="dialogo-firma-fila">
              <span className="tenue ruta-corta" title={ruta ?? ""}>{ruta ? ruta.split(/[\\/]/).pop() : t("digital.ningunArchivo")}</span>
              <button type="button" onClick={elegirArchivo}>{t("digital.elegirArchivo")}</button>
            </div>
            <label>
              {t("digital.contrasena")}
              <input type="password" autoComplete="off" value={contrasena} onChange={(e) => { setContrasena(e.currentTarget.value); setInfoP12(null); }} disabled={!ruta} />
            </label>
            <p className="tenue nota">{t("digital.contrasenaNota")}</p>
            {infoP12 ? <LineaCertificado info={infoP12} /> : (
              <button type="button" onClick={abrirP12} disabled={!ruta || !contrasena}>{t("digital.abrirCertificado")}</button>
            )}
          </div>
        )}

        {tipo === "llavero" && (
          <div className="seccion-origen">
            {identidades === null && <p className="tenue">{t("digital.llaveroCargando")}</p>}
            {identidades?.length === 0 && <p className="tenue">{t("digital.llaveroNinguno")}</p>}
            {!!identidades?.length && (
              <ul className="lista-certificados" role="listbox" aria-label={t("digital.origen")}>
                {identidades.map((i) => (
                  <li key={i.huella}>
                    <label className="casilla">
                      <input type="radio" name="identidad" checked={huella === i.huella} onChange={() => setHuella(i.huella)} />
                      <span>{t("digital.certificado", { nombre: i.info.nombre, emisor: i.info.emisor, hasta: fecha(i.info.hasta) })}</span>
                    </label>
                  </li>
                ))}
              </ul>
            )}
            {identidad && !vigente(identidad.info) && <p className="aviso-error" role="alert">{t("digital.vencido")}</p>}
            <p className="tenue nota">{t("digital.llaveroNota")}</p>
          </div>
        )}

        {tipo === "token" && (
          <div className="seccion-origen">
            <label>
              {t("digital.biblioteca")}
              {bibliotecas.length > 0 ? (
                <select value={modulo} onChange={(e) => { setModulo(e.currentTarget.value); setCertsToken(null); setTokens(null); }}>
                  {[...new Set([...bibliotecas, ...(modulo ? [modulo] : [])])].map((b) => <option key={b} value={b}>{b}</option>)}
                </select>
              ) : (
                <span className="tenue ruta-corta" title={modulo}>{modulo || t("digital.bibliotecaNinguna")}</span>
              )}
            </label>
            <div className="dialogo-firma-fila">
              <button type="button" onClick={elegirBiblioteca}>{t("digital.elegirBiblioteca")}</button>
              <button type="button" onClick={buscarTokens} disabled={!modulo || ocupado}>{t("digital.buscarTokens")}</button>
            </div>
            {tokens?.length === 0 && <p className="tenue">{t("digital.tokensNinguno")}</p>}
            {!!tokens?.length && (
              <>
                <label>
                  {t("digital.token")}
                  <select value={ranura ?? ""} onChange={(e) => { setRanura(Number(e.currentTarget.value)); setCertsToken(null); }}>
                    {tokens.map((x) => <option key={x.ranura} value={x.ranura}>{x.nombre}</option>)}
                  </select>
                </label>
                <label>
                  {t("digital.pin")}
                  <input type="password" autoComplete="off" inputMode="numeric" value={pin} onChange={(e) => setPin(e.currentTarget.value)} />
                </label>
                <p className="tenue nota">{t("digital.pinNota")}</p>
                <button type="button" onClick={buscarToken} disabled={ranura == null || !pin || ocupado}>{t("digital.buscarToken")}</button>
              </>
            )}
            {certsToken?.length === 0 && <p className="tenue">{t("digital.tokenNinguno")}</p>}
            {!!certsToken?.length && (
              <ul className="lista-certificados" role="listbox" aria-label={t("digital.origen")}>
                {certsToken.map((c) => (
                  <li key={`${c.ranura}:${c.id}`}>
                    <label className="casilla">
                      <input type="radio" name="cert-token" checked={elegidoToken === `${c.ranura}:${c.id}`} onChange={() => setElegidoToken(`${c.ranura}:${c.id}`)} />
                      <span>{c.token} · {t("digital.certificado", { nombre: c.info.nombre, emisor: c.info.emisor, hasta: fecha(c.info.hasta) })}</span>
                    </label>
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}

        <fieldset className="opciones">
          <legend>{t("digital.apariencia")}</legend>
          <label className="casilla">
            <input type="radio" name="apariencia" checked={apariencia === "invisible"} onChange={() => setApariencia("invisible")} />
            {t("digital.invisible")}
          </label>
          <label className="casilla">
            <input type="radio" name="apariencia" checked={apariencia === "visible"} disabled={!colocada} onChange={() => setApariencia("visible")} />
            {t("digital.visible")}
          </label>
          <label className="casilla">
            <input type="radio" name="apariencia" checked={apariencia === "texto"} disabled={!colocada} onChange={() => setApariencia("texto")} />
            {t("digital.visibleTexto")}
          </label>
          {!colocada && <p className="tenue nota">{t("digital.sinColocada")}</p>}
          {colocada && variasColocadas && apariencia !== "invisible" && <p className="tenue nota">{t("digital.variasColocadas")}</p>}
          {campo && <p className="tenue nota">{t("digital.enCampo", { campo })}</p>}
        </fieldset>

        <p className={red === "ninguna" ? "nota-red" : "nota-red con-red"} role="note">{textoRed}</p>

        <details className="ajustes-firma">
          <summary>{t("digital.ajustes")}</summary>
          <label>
            {t("digital.tsa")}
            <input type="url" placeholder={t("digital.tsaEjemplo")} value={borrador.tsa} onChange={(e) => { setBorrador({ ...borrador, tsa: e.currentTarget.value }); setNotaAjustes(null); }} />
          </label>
          <p className="tenue nota">{t("digital.tsaAyuda")}</p>
          <label className="casilla">
            <input type="checkbox" checked={borrador.ltv} onChange={(e) => { setBorrador({ ...borrador, ltv: e.currentTarget.checked }); setNotaAjustes(null); }} />
            {t("digital.ltv")}
          </label>
          <div className="dialogo-firma-fila">
            <span className="tenue" role="status">{notaAjustes}</span>
            <button type="button" onClick={guardarAjustes}>{t("digital.guardarAjustes")}</button>
          </div>
        </details>

        {error && (
          <p className="aviso-error" role="alert">
            {error}
          </p>
        )}
        <div className="botones">
          <button type="button" onClick={onCancelar} disabled={ocupado}>
            {t("digital.cancelar")}
          </button>
          <button type="submit" className="principal" disabled={!listo}>
            {ocupado ? t("digital.firmando") : t("digital.firmar")}
          </button>
        </div>
      </form>
    </div>
  );
}
