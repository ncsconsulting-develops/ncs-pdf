// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer
import { listen } from "@tauri-apps/api/event";
import { dirname, desktopDir, join } from "@tauri-apps/api/path";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { relaunch } from "@tauri-apps/plugin-process";
import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import * as api from "./api";
import { DialogoContrasena } from "./dialogos/DialogoContrasena";
import { t } from "./i18n";
import { BarraPestanas } from "./pestanas/BarraPestanas";
import { cambiosEditar, cambiosFirmar, cambiosOrganizar, conCambios, existe, inicial, otrasConCambios, reducir, type Pestana } from "./pestanas/estado";
import { avisosAntesDeCopiar } from "./organizador/avisos";
import { imprimirEnInterfaz } from "./imprimir/web";
import { funciones, plataforma } from "./plataforma";
import { Miniaturas } from "./visor/Miniaturas";
import { Visor } from "./visor/Visor";
import { BarraBusqueda } from "./busqueda/BarraBusqueda";
import { anterior, aplanar, siguiente, vigente, type Resultado } from "./busqueda/resultados";
import { PanelIndice } from "./indice/PanelIndice";
import { AcercaDe } from "./dialogos/AcercaDe";
import { escucharAtajos } from "./menu/atajos";
import { instalarMenu } from "./menu/construir";
import { definicionMenu, type IdMenu } from "./menu/definicion";
import { acercar, ajustarAncho, alejar } from "./visor/zoom";
import { DialogoConfirmar, type Confirmacion } from "./dialogos/DialogoConfirmar";
import { reemplazarConfirmacion } from "./confirmacion";
import { Organizador, type Fuente } from "./organizador/Organizador";
import { borrar, deshacer, desdeDocumento, insertar, rehacer, rotar, type Organizar } from "./organizador/receta";
import { DialogoSeparar } from "./dialogos/DialogoSeparar";
import { Inicio } from "./inicio/Inicio";
import type { IdHerramienta } from "./inicio/herramientas";
import { agregarReciente, CLAVE_RECIENTES, leerRecientes, quitarReciente } from "./inicio/recientes";
import { Cinta, type EstadoHerramientas } from "./cinta/Cinta";
import { CLAVE_CINTA, leerCinta, pestanaDeModo, type IdHerramientaCinta, type IdPestanaCinta } from "./cinta/definicion";
import { idioma } from "./i18n";
import { CLAVE_IDIOMA, leerPreferencia, resolverIdioma, type PreferenciaIdioma } from "./idioma";
import { hayCambiosSinGuardar, pedirReinicio, registrarReinicio } from "./reinicio";
import { DialogoActualizacion } from "./actualizar/DialogoActualizacion";
import { usarActualizar } from "./actualizar/usarActualizar";
import { BarraPropiedades } from "./firmar/BarraPropiedades";
import { CapaFirmas } from "./firmar/CapaFirmas";
import { ANCHO_INICIAL, encajar, enPunto, escalar, girarCaja, mover, type Caja } from "./firmar/colocar";
import { DialogoDibujar } from "./firmar/DialogoDibujar";
import { DialogoIniciales } from "./firmar/DialogoIniciales";
import { cajasIniciales } from "./firmar/iniciales";
import { DialogoImportar } from "./firmar/DialogoImportar";
import * as firmas from "./firmar/estado";
import { formatearFecha, TAMANO_FECHA, type FormatoFecha, type LadoFecha } from "./firmar/fecha";
import * as detectados from "./firmar/lugares";
import { PanelFirmas } from "./firmar/PanelFirmas";
import { DialogoFirmaDigital, type ColocadaDigital } from "./firmar/DialogoFirmaDigital";
import { AvisoFirmado, PanelFirmasDigitales } from "./firmar/PanelFirmasDigitales";
import { campoDeColocada } from "./firmar/digital";
import * as ed from "./editar/estado";
import { BarraEditar, type Objetivo } from "./editar/BarraEditar";
import { CapaEditar } from "./editar/CapaEditar";
import { avisoLetra, caracteresSinLetra, sinLetra } from "./editar/texto";
import { tipoArchivo } from "./convertir/archivos";
import { usarConvertir, type DocConvertir } from "./convertir/usarConvertir";

let contador = 0;
const nuevaClave = () => `p${++contador}`;
let contadorFirmas = 0;
const nuevaColocada = () => `f${++contadorFirmas}`;

/** Preferencias de la próxima firma (se recuerdan en esta computadora). */
interface PrefFirma { ancho: number; fecha: boolean; formato: FormatoFecha; lado: LadoFecha }
const CLAVE_PREF_FIRMA = "ncs-pdf.firma-preferencias";
const CLAVE_FIRMA_ACTIVA = "ncs-pdf.firma-activa";
function leerPrefFirma(): PrefFirma {
  const defecto: PrefFirma = { ancho: ANCHO_INICIAL, fecha: false, formato: "dd-mm-aaaa", lado: "derecha" };
  try {
    const v = JSON.parse(localStorage.getItem(CLAVE_PREF_FIRMA) ?? "null");
    return {
      ancho: typeof v?.ancho === "number" && v.ancho >= 20 && v.ancho <= 600 ? v.ancho : defecto.ancho,
      fecha: typeof v?.fecha === "boolean" ? v.fecha : defecto.fecha,
      formato: ["dd-mm-aaaa", "d de mes de aaaa", "aaaa-mm-dd"].includes(v?.formato) ? v.formato : defecto.formato,
      lado: v?.lado === "debajo" ? "debajo" : defecto.lado,
    };
  } catch {
    return defecto;
  }
}
const sinExtension = (nombre: string) => nombre.replace(/\.pdf$/i, "");


export function App() {
  const [estado, despachar] = useReducer(reducir, inicial);
  const [lateral, setLateral] = useState(true);
  const [aviso, setAviso] = useState<string | null>(null);
  const [acercaDe, setAcercaDe] = useState(false);
  const [panel, setPanel] = useState<"paginas" | "indice">("paginas");
  const [indices, setIndices] = useState<Record<string, api.OutlineItem[]>>({});
  const vacia = { abierta: false, texto: "", buscado: null as string | null, resultados: [] as Resultado[], actual: -1, buscando: false };
  const [busq, setBusq] = useState(vacia);
  /** Contraseñas de las pestañas cifradas, solo en memoria (para imprimir). */
  const contrasenas = useRef(new Map<string, string>());
  const anchoVisor = useRef(800);
  /** Archivos recientes: solo rutas, guardadas en esta computadora. */
  const [recientes, setRecientes] = useState<string[]>(() => leerRecientes(localStorage.getItem(CLAVE_RECIENTES)));
  useEffect(() => {
    localStorage.setItem(CLAVE_RECIENTES, JSON.stringify(recientes));
  }, [recientes]);
  /** Lo que hay que hacer con un documento apenas termine de abrirse (desde una herramienta del inicio). */
  const [pendiente, setPendiente] = useState<{ clave: string; accion: IdHerramienta } | null>(null);
  /** Información de cada documento abierto (de las pestañas y los extras), para las miniaturas del organizador. */
  const [fuentes, setFuentes] = useState<Record<api.DocId, Fuente>>({});
  /** Archivo a mostrar en el Finder desde el aviso (después de separar). */
  const [revelar, setRevelar] = useState<string | null>(null);
  const [separando, setSeparando] = useState<string | null>(null);
  const [pideClave, setPideClave] = useState<{ nombre: string; id: api.DocId; resolver: (c: string | null) => void } | null>(null);
  const [confirmacion, setConfirmacion] = useState<(Confirmacion & { resolver: (si: boolean) => void }) | null>(null);
  const confirmar = useCallback(
    (c: Confirmacion) =>
      new Promise<boolean>((resolver) => setConfirmacion((anterior) => reemplazarConfirmacion(anterior, c, resolver))),
    [],
  );
  const estadoRef = useRef(estado);
  estadoRef.current = estado;

  // Reiniciar (idioma, actualización): con cambios sin guardar pregunta antes, como al salir.
  useEffect(
    () =>
      registrarReinicio({
        hayCambios: () => hayCambiosSinGuardar(estadoRef.current.pestanas),
        confirmar,
        reiniciar: async () => {
          await api.marcarCambios(false).catch(() => {});
          try {
            await relaunch();
          } catch (e) {
            // No se reinició: el proceso tiene que volver a frenar ⌘Q si hay cambios sin guardar.
            await api.marcarCambios(hayCambiosSinGuardar(estadoRef.current.pestanas)).catch(() => {});
            throw e;
          }
        },
      }),
    [confirmar],
  );

  // Actualizaciones firmadas: búsqueda automática (se puede apagar en «Acerca de») y a mano desde el menú.
  const actualizar = usarActualizar();

  // Idioma elegido en el menú (se aplica al volver a abrir la app).
  const [prefIdioma, setPrefIdioma] = useState<PreferenciaIdioma>(() => leerPreferencia(localStorage.getItem(CLAVE_IDIOMA)));
  /** Sube al elegir idioma: rearma el menú siempre (macOS desmarca la casilla si se vuelve a elegir la marcada). */
  const [vueltaMenu, setVueltaMenu] = useState(0);
  const elegirIdioma = async (pref: PreferenciaIdioma) => {
    localStorage.setItem(CLAVE_IDIOMA, pref);
    setPrefIdioma(pref);
    setVueltaMenu((n) => n + 1);
    // Si con la nueva preferencia el idioma es el mismo que se está usando, no hace falta reiniciar.
    if (resolverIdioma(pref, navigator.language) === idioma) return;
    const ahora = await confirmar({
      titulo: t("idioma.titulo"),
      texto: t("idioma.texto"),
      confirmar: t("idioma.reiniciar"),
      cancelar: t("idioma.masTarde"),
    });
    if (ahora) await pedirReinicio("idioma");
  };

  // Cinta: la última pestaña usada se recuerda y un documento nuevo se abre en ella.
  const [cinta, setCinta] = useState<IdPestanaCinta>(() => leerCinta(localStorage.getItem(CLAVE_CINTA)));
  const cintaRef = useRef(cinta);
  cintaRef.current = cinta;
  useEffect(() => {
    localStorage.setItem(CLAVE_CINTA, cinta);
  }, [cinta]);

  // Firma visual: biblioteca (de esta computadora), firma elegida, lugares detectados y preferencias.
  const [biblioteca, setBiblioteca] = useState<api.FirmaGuardada[]>([]);
  const [firmaActiva, setFirmaActiva] = useState<string | null>(() => localStorage.getItem(CLAVE_FIRMA_ACTIVA));
  const [lugares, setLugares] = useState<Record<api.DocId, detectados.Lugares>>({});
  const lugaresRef = useRef(lugares);
  lugaresRef.current = lugares;
  const [mostrarLugares, setMostrarLugares] = useState(true);
  const [colocando, setColocando] = useState(false);
  const [prefFirma, setPrefFirma] = useState<PrefFirma>(leerPrefFirma);
  const [dibujando, setDibujando] = useState(false);
  const [importando, setImportando] = useState<string | null>(null);
  /** Pestaña para la que está abierto el diálogo de firma con certificado. */
  const [firmandoDigital, setFirmandoDigital] = useState<string | null>(null);
  const [panelDigital, setPanelDigital] = useState(false);
  /** Estado de las firmas digitales de cada documento abierto (se comprueban una vez, sin red). */
  const [verificaciones, setVerificaciones] = useState<Record<api.DocId, api.EstadoFirma[] | "error">>({});
  /** Diálogo «Iniciales en cada hoja» abierto (para la pestaña activa). */
  const [poniendoIniciales, setPoniendoIniciales] = useState(false);
  // Editar: herramienta elegida, preferencias de lo próximo y párrafos leídos de cada página.
  const [herramientaEditar, setHerramientaEditar] = useState<ed.Herramienta | null>(null);
  const [prefEditar, setPrefEditar] = useState<ed.PrefEditar>(() => ed.leerPref(localStorage.getItem(ed.CLAVE_PREF_EDITAR)));
  useEffect(() => {
    localStorage.setItem(ed.CLAVE_PREF_EDITAR, JSON.stringify(ed.paraRecordar(prefEditar)));
  }, [prefEditar]);
  const [bloques, setBloques] = useState<Record<string, api.BloqueTexto[]>>({});
  const bloquesPedidos = useRef(new Set<string>());
  const pedirBloques = useCallback((id: api.DocId, pagina: number) => {
    const k = `${id}:${pagina}`;
    if (bloquesPedidos.current.has(k)) return;
    bloquesPedidos.current.add(k);
    api
      .bloquesTexto(id, pagina)
      .then((bs) => setBloques((m) => ({ ...m, [k]: bs })))
      .catch(() => setBloques((m) => ({ ...m, [k]: [] })));
  }, []);
  /** Lugar elegido cuando todavía no había firmas: se firma ahí apenas se guarde la primera. */
  const lugarPendiente = useRef<{ clave: string; lugar: api.LugarFirma } | null>(null);
  useEffect(() => {
    api.firmasListar().then(setBiblioteca).catch(() => {});
  }, []);
  useEffect(() => {
    localStorage.setItem(CLAVE_PREF_FIRMA, JSON.stringify(prefFirma));
  }, [prefFirma]);
  useEffect(() => {
    if (firmaActiva) localStorage.setItem(CLAVE_FIRMA_ACTIVA, firmaActiva);
  }, [firmaActiva]);
  /** La firma elegida, o la primera de la biblioteca. */
  const firmaElegida = biblioteca.find((f) => f.id === firmaActiva) ?? biblioteca[0] ?? null;

  const activa: Pestana | undefined = estado.pestanas.find((p) => p.clave === estado.activa);

  const cargarInfo = useCallback(async (clave: string, id: api.DocId) => {
    try {
      const info = await api.infoDocumento(id);
      const pestana = estadoRef.current.pestanas.find((p) => p.clave === clave);
      const titulo = pestana?.titulo ?? "";
      if (pestana?.ruta) setRecientes((r) => agregarReciente(r, pestana.ruta));
      setFuentes((f) => ({ ...f, [id]: { info, titulo, cifrado: info.cifrado || contrasenas.current.has(clave) } }));
      despachar({ tipo: "lista", clave, id, info });
      if (cintaRef.current === "organizar") despachar({ tipo: "organizar", clave });
      else if (cintaRef.current === "firmar") despachar({ tipo: "firmar", clave });
      else if (cintaRef.current === "editar") despachar({ tipo: "editar", clave });
      api.indice(id).then((items) => setIndices((m) => ({ ...m, [clave]: items }))).catch(() => {});
    } catch (e) {
      despachar({ tipo: "error", clave, error: api.comoError(e) });
    }
  }, []);

  /** Abre `ruta` en la pestaña `clave` (ya creada con la acción «abrir»). */
  const cargarEn = useCallback(
    async (clave: string, ruta: string) => {
      try {
        const r = await api.abrirDocumento(ruta);
        // La pestaña se cerró mientras abría: liberar el documento en el motor.
        if (!existe(estadoRef.current, clave)) {
          api.cerrarDocumento(r.id).catch(() => {});
          return;
        }
        if (r.locked) despachar({ tipo: "bloqueada", clave, id: r.id });
        else await cargarInfo(clave, r.id);
      } catch (e) {
        despachar({ tipo: "error", clave, error: api.comoError(e) });
      }
    },
    [cargarInfo],
  );

  /** Abre `ruta` en una pestaña (o activa la que ya la muestra) y devuelve su clave. */
  const abrirRuta = useCallback(
    async (ruta: string): Promise<string> => {
      const ya = estadoRef.current.pestanas.find((p) => p.ruta === ruta && p.estado !== "error");
      if (ya) {
        despachar({ tipo: "activar", clave: ya.clave });
        return ya.clave;
      }
      const clave = nuevaClave();
      despachar({ tipo: "abrir", clave, ruta });
      await cargarEn(clave, ruta);
      return clave;
    },
    [cargarEn],
  );

  /** Documentos ya cerrados en el motor (los ids no se reutilizan): evita cerrar dos veces. */
  const cerrados = useRef(new Set<api.DocId>());
  /** Cierra documentos en el motor y olvida su información. */
  const liberarIds = useCallback((ids: Array<api.DocId | null>) => {
    const nuevos = ids.filter((id): id is api.DocId => id != null && !cerrados.current.has(id));
    if (!nuevos.length) return;
    for (const id of nuevos) {
      cerrados.current.add(id);
      api.cerrarDocumento(id).catch(() => {});
    }
    setFuentes((f) => {
      const g = { ...f };
      for (const id of nuevos) delete g[id];
      return g;
    });
  }, []);
  /** Libera en el motor el documento de la pestaña y sus extras. */
  const liberar = useCallback((p: Pestana) => liberarIds([p.id, ...p.extras]), [liberarIds]);

  const abrirDialogo = useCallback(async () => {
    const elegidos = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    for (const ruta of [elegidos ?? []].flat()) await abrirRuta(ruta);
  }, [abrirRuta]);

  const imprimirPestana = useCallback(async (p: Pestana) => {
    if (p.id == null || p.estado !== "lista") return;
    try {
      if (funciones().imprimirNativo) await api.imprimir(p.id, contrasenas.current.get(p.clave) ?? null);
      else {
        const id = p.id;
        const info = await api.infoDocumento(id).catch(() => Promise.reject("Documento"));
        await imprimirEnInterfaz(id, info, api.urlPagina, {
          alPreparar: () => setAviso(t("imprimir.preparando")),
          alAbrir: () => setAviso(null),
        });
      }
    } catch (e) {
      setAviso(t("imprimir.error", { motivo: api.mensajeImpresion(e, t) }));
    }
  }, []);

  const cerrar = useCallback(
    async (clave: string) => {
      const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
      if (!p) return;
      if (conCambios(p)) {
        const si = await confirmar({
          titulo: t("organizar.descartarTitulo"),
          texto: t("organizar.descartarTexto", { nombre: p.titulo }),
          confirmar: t("organizar.descartar"),
          cancelar: t("organizar.cancelar"),
          peligro: true,
        });
        if (!si) return;
      }
      const actual = estadoRef.current.pestanas.find((x) => x.clave === clave);
      if (!actual) return;
      contrasenas.current.delete(clave);
      liberar(actual);
      despachar({ tipo: "cerrar", clave });
    },
    [confirmar, liberar],
  );

  /** Vuelve a abrir desde el disco las pestañas que muestran `ruta` (después de guardar encima). */
  const recargarRuta = useCallback(
    async (ruta: string) => {
      for (const p of estadoRef.current.pestanas.filter((x) => x.ruta === ruta)) {
        liberar(p);
        contrasenas.current.delete(p.clave);
        despachar({ tipo: "recargar", clave: p.clave });
        await cargarEn(p.clave, ruta);
      }
    },
    [liberar, cargarEn],
  );

  const recetaDe = (clave: string, f: (o: Organizar) => Organizar) => {
    const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
    if (!p?.organizar) return;
    const nueva = f(p.organizar);
    if (nueva !== p.organizar) despachar({ tipo: "receta", clave, organizar: nueva });
  };

  /** Avisa lo que la copia armada pierde (firmas, contraseña, anotaciones). Devuelve si el usuario sigue. */
  const confirmarAvisos = useCallback(
    async (docs: api.DocId[]) => {
      const avisos = avisosAntesDeCopiar(docs.map((id) => fuentes[id]).filter(Boolean));
      if (!avisos.length) return true;
      const textos = { firmas: "organizar.avisoFirmas", contrasena: "organizar.avisoContrasena" };
      return confirmar({
        titulo: t("organizar.avisoTitulo"),
        texto: avisos.map((a) => t(textos[a])).join(" "),
        confirmar: t("organizar.continuar"),
        cancelar: t("organizar.cancelar"),
      });
    },
    [fuentes, confirmar],
  );

  /** Si escribir en `destino` haría perder cambios sin guardar de otra pestaña, pregunta antes. */
  const confirmarSobrescribir = useCallback(
    async (destino: string, excepto?: string) => {
      const afectadas = otrasConCambios(estadoRef.current, destino, excepto);
      if (!afectadas.length) return true;
      return confirmar({
        titulo: t("organizar.descartarTitulo"),
        texto: t("organizar.sobrescribirTexto", { nombre: afectadas[0].titulo }),
        confirmar: t("organizar.descartar"),
        cancelar: t("organizar.cancelar"),
        peligro: true,
      });
    },
    [confirmar],
  );

  /** Guardar encima del archivo de esta pestaña perdería otros cambios suyos (`texto`): pregunta. */
  const confirmarPerder = useCallback(
    (texto: string) =>
      confirmar({
        titulo: t("organizar.descartarTitulo"),
        texto: t(texto),
        confirmar: t("organizar.descartar"),
        cancelar: t("organizar.cancelar"),
        peligro: true,
      }),
    [confirmar],
  );

  /**
   * Diálogo de guardar del sistema (que confirma si se reemplaza un archivo). Devuelve el destino con `.<ext>`
   * (por omisión `.pdf`), o null si se canceló. `filtro`: nombre del tipo de archivo en el diálogo.
   */
  const pedirDestino = useCallback(
    async (carpeta: string, nombre: string, ext = "pdf", filtro = "PDF"): Promise<string | null> => {
      const elegido = await save({ defaultPath: await join(carpeta, nombre), filters: [{ name: filtro, extensions: [ext] }] });
      if (!elegido) return null;
      const conExtension = elegido.toLowerCase().endsWith(`.${ext.toLowerCase()}`);
      const destino = conExtension ? elegido : `${elegido}.${ext}`;
      // El diálogo confirmó reemplazar «elegido», no «elegido.<ext>»: si ese ya existe, preguntar.
      if (!conExtension && (await api.existe(destino).catch(() => false))) {
        const nombreDestino = destino.split(/[\\/]/).pop() ?? destino;
        const si = await confirmar({
          titulo: t("organizar.reemplazarTitulo", { nombre: nombreDestino }),
          texto: t("organizar.reemplazarTexto"),
          confirmar: t("organizar.reemplazar"),
          cancelar: t("organizar.cancelar"),
          peligro: true,
        });
        if (!si) return null;
      }
      return destino;
    },
    [confirmar],
  );

  // Convertir (etapa 6): los flujos viven en `convertir/usarConvertir.ts`; aquí solo se enganchan.
  const convertir = usarConvertir({
    confirmar,
    pedirDestino,
    avisar: (texto, ruta) => {
      setRevelar(ruta ?? null);
      setAviso(texto);
    },
    confirmarSobrescribir: (destino) => confirmarSobrescribir(destino),
    abrirPdf: async (ruta) => {
      await recargarRuta(ruta);
      await abrirRuta(ruta);
    },
  });
  /** El documento de la pestaña, si se puede convertir (una composición nueva todavía no es un archivo). */
  const docConvertir = (p: Pestana | undefined): DocConvertir | null =>
    p?.estado === "lista" && p.id != null && p.info ? { id: p.id, ruta: p.ruta, total: p.info.page_count, conCambios: conCambios(p) } : null;

  /**
   * «Guardar como». En modo leer guarda el archivo tal cual (byte a byte: conserva anotaciones, formularios,
   * firmas y contraseña). En modo organizar (o al extraer) arma un PDF nuevo con la receta, con avisos.
   */
  const guardar = useCallback(
    async (clave: string, soloSeleccion: boolean) => {
      const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
      if (!p) return;
      const copiaDirecta = !soloSeleccion && p.modo === "leer" && p.id != null;
      const o = copiaDirecta ? null : p.organizar;
      if (!copiaDirecta && !o) return;
      const paginas = o ? (soloSeleccion ? o.seleccion.map((i) => o.paginas[i]) : o.paginas) : [];
      if (!copiaDirecta && paginas.length === 0) return;
      if (!copiaDirecta && !(await confirmarAvisos([...new Set(paginas.map((x) => x.doc))]))) return;
      const carpeta = p.ruta ? await dirname(p.ruta) : await desktopDir();
      const base = p.ruta ? sinExtension(p.titulo) : t("organizar.nombreCombinado");
      let nombre = p.ruta ? `${base}-${t("organizar.sufijo")}.pdf` : `${base}.pdf`;
      if (soloSeleccion && o) {
        const sel = o.seleccion;
        const seguidas = sel.every((x, i) => i === 0 || x === sel[i - 1] + 1);
        nombre = seguidas
          ? `${base}-${t("organizar.sufijoPaginas")}-${sel[0] + 1}-${sel[sel.length - 1] + 1}.pdf`
          : `${base}-${t("organizar.sufijoExtracto")}.pdf`;
      }
      const destino = await pedirDestino(carpeta, nombre);
      if (!destino) return;
      // Guardar encima del propio archivo recarga la pestaña: las firmas colocadas sin guardar se perderían.
      if (
        destino === p.ruta && !soloSeleccion && !copiaDirecta && (cambiosFirmar(p) || cambiosEditar(p)) &&
        !(await confirmarPerder(cambiosFirmar(p) ? "firmar.perderFirmas" : "editar.perderEdiciones"))
      )
        return;
      // Guardar la receta completa encima del propio archivo no pierde nada de esta pestaña; el resto sí.
      if (!(await confirmarSobrescribir(destino, !soloSeleccion && !copiaDirecta ? clave : undefined))) return;
      try {
        if (copiaDirecta) await api.guardarCopia(p.id!, destino);
        else await api.componer(paginas, destino);
      } catch (e) {
        setAviso(t("organizar.errorGuardar", { motivo: api.mensajeError(api.comoError(e), t) }));
        return;
      }
      setRevelar(null);
      setAviso(t("organizar.guardado", { ruta: destino }));
      if (soloSeleccion || copiaDirecta) {
        await recargarRuta(destino);
        return;
      }
      const ahora = estadoRef.current.pestanas.find((x) => x.clave === clave);
      if (ahora && ahora.id == null) {
        // Composición nueva (juntar): se cierra y se abre el archivo guardado.
        liberar(ahora);
        despachar({ tipo: "cerrar", clave });
        await recargarRuta(destino);
        await abrirRuta(destino);
        return;
      }
      if (ahora?.organizar) {
        liberarIds(ahora.extras);
        despachar({ tipo: "guardado", clave });
      }
      await recargarRuta(destino);
    },
    [confirmarAvisos, confirmarSobrescribir, confirmarPerder, pedirDestino, liberar, liberarIds, recargarRuta, abrirRuta],
  );

  /** Abre un PDF solo para usar sus páginas (juntar o insertar). Pide la contraseña si hace falta. */
  const abrirExtra = useCallback(async (ruta: string): Promise<{ id: api.DocId; info: api.DocInfo } | null> => {
    const nombre = ruta.split(/[\\/]/).pop() || ruta;
    let id: api.DocId | null = null;
    try {
      const r = await api.abrirDocumento(ruta);
      id = r.id;
      let cifrado = false;
      if (r.locked) {
        const clave = await new Promise<string | null>((resolver) => setPideClave({ nombre, id: r.id, resolver }));
        setPideClave(null);
        if (clave === null) {
          api.cerrarDocumento(r.id).catch(() => {});
          setAviso(t("organizar.omitido", { nombre }));
          return null;
        }
        cifrado = true;
      }
      const info = await api.infoDocumento(r.id);
      setFuentes((f) => ({ ...f, [r.id]: { info, titulo: nombre, cifrado: cifrado || info.cifrado } }));
      return { id: r.id, info };
    } catch (e) {
      if (id != null) api.cerrarDocumento(id).catch(() => {});
      setAviso(`${nombre}: ${t(`errores.${api.comoError(e).tipo}`)}`);
      return null;
    }
  }, []);

  const elegirPdfs = async () => {
    const elegidos = await open({ multiple: true, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    return [elegidos ?? []].flat();
  };

  const juntar = useCallback(async () => {
    const rutas = await elegirPdfs();
    const abiertos = [];
    for (const ruta of rutas) {
      const a = await abrirExtra(ruta);
      if (a) abiertos.push(a);
    }
    if (!abiertos.length) return;
    const paginas = abiertos.flatMap((a) => desdeDocumento(a.id, a.info.page_count).paginas);
    despachar({
      tipo: "composicion",
      clave: nuevaClave(),
      titulo: t("organizar.sinTitulo"),
      organizar: { ...desdeDocumento(0, 0), paginas },
      extras: abiertos.map((a) => a.id),
    });
  }, [abrirExtra]);

  const insertarPdf = useCallback(
    async (clave: string) => {
      const rutas = await elegirPdfs();
      const refs: api.PaginaRef[] = [];
      const abiertos: api.DocId[] = [];
      for (const ruta of rutas) {
        const a = await abrirExtra(ruta);
        if (!a) continue;
        abiertos.push(a.id);
        refs.push(...desdeDocumento(a.id, a.info.page_count).paginas);
      }
      // Si la pestaña se cerró mientras se elegía, liberar lo abierto.
      if (!existe(estadoRef.current, clave)) {
        liberarIds(abiertos);
        return;
      }
      for (const id of abiertos) despachar({ tipo: "extras", clave, id });
      recetaDe(clave, (o) => insertar(o, o.seleccion.length ? Math.max(...o.seleccion) + 1 : o.paginas.length, refs));
    },
    [abrirExtra, liberarIds],
  );

  const separarEn = useCallback(async (clave: string, grupos: number[][]) => {
    setSeparando(null);
    const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
    const o = p?.organizar;
    if (!p || !o) return;
    const usados = [...new Set(grupos.flat().map((i) => o.paginas[i].doc))];
    if (!(await confirmarAvisos(usados))) return;
    const carpeta = await open({ directory: true, defaultPath: p.ruta ? await dirname(p.ruta) : await desktopDir() });
    if (typeof carpeta !== "string") return;
    const base = p.ruta ? sinExtension(p.titulo) : t("organizar.nombreCombinado");
    try {
      const r = await api.separar(grupos.map((g) => g.map((i) => o.paginas[i])), carpeta, base);
      setRevelar(r.rutas[0] ?? null);
      setAviso(
        r.error
          ? t("separar.parcial", { n: r.rutas.length, motivo: api.mensajeError(r.error, t) })
          : t("separar.listo", { n: r.rutas.length, carpeta }),
      );
    } catch (e) {
      setRevelar(null);
      setAviso(t("organizar.errorGuardar", { motivo: api.mensajeError(api.comoError(e), t) }));
    }
  }, [confirmarAvisos]);

  // ── Firma visual ──────────────────────────────────────────────────────────────────────────────────────

  /** Pasa la pestaña de documento `clave` a una pestaña de la cinta y la recuerda. */
  const irACinta = useCallback((clave: string, destino: IdPestanaCinta) => {
    const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
    if (!p || p.estado !== "lista") return;
    // Una composición nueva (juntar) solo se puede organizar.
    if (p.id == null && destino !== "organizar") return;
    setCinta(destino);
    setColocando(false);
    // Al salir de Editar, lo que se estaba escribiendo queda escrito (o desaparece si quedó vacío).
    if (p.editar && destino !== "editar") {
      const f = ed.terminarEdicion(p.editar);
      if (f !== p.editar) despachar({ tipo: "ediciones", clave, editar: f });
    }
    despachar({ tipo: destino === "inicio" || destino === "convertir" ? "leer" : destino, clave });
  }, []);

  /** Cambia lo editado de una pestaña. */
  const editarDe = (clave: string, f: (x: ed.Editar) => ed.Editar) => {
    const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
    if (!p?.editar) return;
    const nueva = f(p.editar);
    if (nueva !== p.editar) despachar({ tipo: "ediciones", clave, editar: nueva });
  };

  /** Elige una herramienta de Editar (o la suelta si ya estaba elegida y `alternar`). */
  const elegirHerramienta = (clave: string, h: ed.Herramienta, alternar: boolean) => {
    const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
    if (!p?.info || p.id == null) return;
    // No se puede con este documento (p. ej., desde el menú): se dice por qué.
    const motivo = ed.motivoBloqueo(p.info, h);
    if (motivo) {
      setRevelar(null);
      setAviso(t(motivo));
      return;
    }
    if (p.modo !== "editar") irACinta(clave, "editar");
    editarDe(clave, (x) => ed.seleccionar(x, null));
    setHerramientaEditar((actual) => (alternar && actual === h ? null : h));
  };

  /** Cambia las firmas colocadas de una pestaña. */
  const firmasDe = (clave: string, f: (x: firmas.Firmar) => firmas.Firmar) => {
    const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
    if (!p?.firmar) return;
    const nueva = f(p.firmar);
    if (nueva !== p.firmar) despachar({ tipo: "firmas", clave, firmar: nueva });
  };

  // Los lugares de firma se detectan de a pocas páginas mientras el documento está en Firmar: primero las que
  // se ven y después el resto, así las páginas se siguen dibujando entre un pedido y otro.
  const detectando = useRef(new Set<api.DocId>());
  useEffect(() => {
    if (activa?.modo !== "firmar" || activa.id == null || !activa.info) return;
    const id = activa.id;
    const n = activa.info.page_count;
    if (detectando.current.has(id)) return;
    detectando.current.add(id);
    (async () => {
      let d = lugaresRef.current[id] ?? detectados.nuevos(n);
      for (;;) {
        // Se pausa si el documento sale de Firmar (o se cierra); sigue al volver.
        const p = estadoRef.current.pestanas.find((x) => x.id === id && x.modo === "firmar");
        const tanda = p && detectados.siguienteTanda(d, p.pagina);
        if (!tanda) break;
        try {
          d = detectados.registrar(d, tanda[0], tanda[1], await api.lugaresFirma(id, tanda[0], tanda[1]));
        } catch {
          // El documento se cerró: se deja. Si no, esa tanda queda sin lugares y se sigue.
          if (!estadoRef.current.pestanas.some((x) => x.id === id)) break;
          d = detectados.fallo(d, tanda[0], tanda[1]);
        }
        setLugares((m) => ({ ...m, [id]: d }));
      }
      detectando.current.delete(id);
    })();
  }, [activa?.modo, activa?.id, activa?.info, activa?.pagina]);

  /** Coloca la firma `f` en la página: encajada en un lugar detectado o centrada en un punto. */
  const colocarFirma = useCallback(
    (clave: string, f: api.FirmaGuardada, pagina: number, donde: { lugar: api.LugarFirma } | { x: number; y: number }) => {
      const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
      const tam = p?.info?.pages[pagina];
      if (!p?.firmar || !tam) return;
      const proporcion = f.ancho / Math.max(1, f.alto);
      const caja = "lugar" in donde ? encajar(proporcion, donde.lugar.rect) : enPunto(proporcion, prefFirma.ancho, donde.x, donde.y, tam);
      firmasDe(clave, (x) => firmas.agregar(x, { clave: nuevaColocada(), firma: f.id, pagina, caja, fecha: prefFirma.fecha, rotacion: 0 }));
    },
    [prefFirma],
  );

  /** Clic en un lugar detectado: firma ahí con la firma elegida (o pide dibujar la primera). */
  const firmarEnLugar = (clave: string, l: api.LugarFirma) => {
    if (!firmaElegida) {
      lugarPendiente.current = { clave, lugar: l };
      setDibujando(true);
      return;
    }
    colocarFirma(clave, firmaElegida, l.pagina, { lugar: l });
  };

  /** Una firma nueva entra a la biblioteca, queda elegida y, si había un lugar esperando, se coloca ahí. */
  const firmaNueva = (f: api.FirmaGuardada) => {
    setBiblioteca((b) => [...b, f]);
    setFirmaActiva(f.id);
    const pend = lugarPendiente.current;
    lugarPendiente.current = null;
    if (pend) colocarFirma(pend.clave, f, pend.lugar.pagina, { lugar: pend.lugar });
  };

  const importarFirma = useCallback(async () => {
    const elegido = await open({ multiple: false, filters: [{ name: t("firmar.imagenes"), extensions: ["png", "jpg", "jpeg"] }] });
    if (typeof elegido === "string") setImportando(elegido);
  }, []);

  const borrarDeBiblioteca = async (f: api.FirmaGuardada) => {
    const si = await confirmar({
      titulo: t("firmar.borrarTitulo", { nombre: f.nombre }),
      texto: t("firmar.borrarTexto"),
      confirmar: t("firmar.borrar"),
      cancelar: t("organizar.cancelar"),
      peligro: true,
    });
    if (!si) return;
    try {
      await api.firmasBorrar(f.id);
    } catch (e) {
      setRevelar(null);
      setAviso(t("firmar.errorBiblioteca", { motivo: api.mensajeError(api.comoError(e), t) }));
      return;
    }
    setBiblioteca((b) => b.filter((x) => x.id !== f.id));
    for (const p of estadoRef.current.pestanas) if (p.firmar) firmasDe(p.clave, (x) => firmas.quitarFirma(x, f.id));
  };

  /** Formato y posición de la fecha de un documento: los elegidos en él o, si no, las preferencias. */
  const fechaDe = (p: Pestana): firmas.FechaDoc => p.firmar?.fecha ?? { formato: prefFirma.formato, lado: prefFirma.lado };

  /** Guarda una copia firmada (por defecto `<nombre>-firmado.pdf`; sobrescribir solo si se elige y confirma). */
  const guardarFirmado = useCallback(
    async (clave: string) => {
      const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
      if (!p || p.id == null || !p.info) return;
      const f = p.firmar;
      if (!f?.colocadas.length) {
        setRevelar(null);
        setAviso(t("firmar.ninguna"));
        return;
      }
      const textosAviso = {
        digital: ["firmar.avisoDigitalTitulo", "firmar.avisoDigitalTexto"],
        restringido: ["firmar.avisoRestringidoTitulo", "firmar.avisoRestringidoTexto"],
      } as const;
      for (const a of firmas.avisosAlFirmar(p.info)) {
        const [titulo, texto] = textosAviso[a];
        const si = await confirmar({
          titulo: t(titulo),
          texto: t(texto),
          confirmar: t("organizar.continuar"),
          cancelar: t("organizar.cancelar"),
        });
        if (!si) return;
      }
      const destino = await pedirDestino(await dirname(p.ruta), `${sinExtension(p.titulo)}-${t("firmar.sufijo")}.pdf`);
      if (!destino) return;
      if (
        destino === p.ruta && (cambiosOrganizar(p) || cambiosEditar(p)) &&
        !(await confirmarPerder(cambiosOrganizar(p) ? "firmar.perderOrganizar" : "editar.perderEdiciones"))
      )
        return;
      if (!(await confirmarSobrescribir(destino, destino === p.ruta ? clave : undefined))) return;
      const { estampas, textos } = firmas.paraGuardar(
        f,
        { ...(f.fecha ?? { formato: prefFirma.formato, lado: prefFirma.lado }), idioma, hoy: new Date(), tamano: TAMANO_FECHA },
        p.info.pages,
      );
      let modo: api.ModoFirma;
      try {
        modo = await api.firmar(p.id, estampas, textos, destino);
      } catch (e) {
        setRevelar(null);
        setAviso(t("firmar.error", { motivo: api.mensajeError(api.comoError(e), t) }));
        return;
      }
      despachar({ tipo: "firmado", clave });
      setRevelar(destino);
      setAviso(t(modo === "incremental" ? "firmar.guardadoIncremental" : "firmar.guardado", { ruta: destino }));
      await recargarRuta(destino);
      if (destino !== p.ruta) await abrirRuta(destino);
    },
    [confirmar, confirmarPerder, pedirDestino, confirmarSobrescribir, prefFirma.formato, prefFirma.lado, recargarRuta, abrirRuta],
  );

  /** Guarda una copia con lo escrito y editado (por defecto `<nombre>-editado.pdf`; sobrescribir solo si se elige y confirma). */
  const guardarEditado = useCallback(
    async (clave: string) => {
      const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
      if (!p || p.id == null || !p.info || !p.editar) return;
      const f = ed.terminarEdicion(p.editar);
      if (f !== p.editar) despachar({ tipo: "ediciones", clave, editar: f });
      if (!ed.hayCambios(f)) {
        setRevelar(null);
        setAviso(t("editar.ninguna"));
        return;
      }
      const soloCubren = ed.tapasSoloCubren(f);
      if (
        soloCubren > 0 &&
        !(await confirmar({
          titulo: t("editar.soloCubrenTitulo"),
          texto: t("editar.soloCubrenTexto", { n: soloCubren }),
          confirmar: t("organizar.continuar"),
          cancelar: t("organizar.cancelar"),
        }))
      )
        return;
      if (
        ed.permisos(p.info).incremental &&
        !(await confirmar({
          titulo: t("editar.incrementalTitulo"),
          texto: t("editar.incrementalTexto"),
          confirmar: t("organizar.continuar"),
          cancelar: t("organizar.cancelar"),
        }))
      )
        return;
      const sinLetras = caracteresSinLetra(f.elementos);
      if (
        sinLetras &&
        !(await confirmar({
          titulo: t("editar.sinLetraTitulo"),
          texto: t("editar.sinLetraTexto", { letras: [...sinLetras].join(" ") }),
          confirmar: t("organizar.continuar"),
          cancelar: t("organizar.cancelar"),
        }))
      )
        return;
      const destino = await pedirDestino(await dirname(p.ruta), `${sinExtension(p.titulo)}-${t("editar.sufijo")}.pdf`);
      if (!destino) return;
      if (
        destino === p.ruta && (cambiosOrganizar(p) || cambiosFirmar(p)) &&
        !(await confirmarPerder(cambiosFirmar(p) ? "firmar.perderFirmas" : "firmar.perderOrganizar"))
      )
        return;
      if (!(await confirmarSobrescribir(destino, destino === p.ruta ? clave : undefined))) return;
      let r: api.ResultadoEdicion;
      try {
        r = await api.editar(p.id, ed.paraGuardar(f), destino);
      } catch (e) {
        setRevelar(null);
        const err = api.comoError(e);
        setAviso(t("editar.error", { motivo: err.tipo === "Certificado" ? t("editar.avisoCertificado") : api.mensajeError(err, t) }));
        return;
      }
      despachar({ tipo: "editado", clave });
      setRevelar(destino);
      const partes = [t(r.modo === "incremental" ? "editar.guardadoIncremental" : "editar.guardado", { ruta: destino })];
      if (r.sustituidas > 0) partes.push(t("editar.avisoSustituidas", { n: r.sustituidas }));
      if (r.sin_letra) partes.push(t("editar.avisoSinLetra"));
      setAviso(partes.join(" "));
      await recargarRuta(destino);
      if (destino !== p.ruta) await abrirRuta(destino);
    },
    [confirmar, confirmarPerder, pedirDestino, confirmarSobrescribir, recargarRuta, abrirRuta],
  );

  /** Firma con certificado y guarda una copia (`<nombre>-firmado.pdf`). Devuelve el error para el diálogo,
   * `""` si se canceló el guardado o `null` si salió bien. */
  const firmarDigitalmente = useCallback(
    async (clave: string, origen: api.Origen, apariencia: api.AparienciaUi | null, campo: string | null, colocada: string | null): Promise<string | null> => {
      const p = estadoRef.current.pestanas.find((x) => x.clave === clave);
      if (!p || p.id == null) return null;
      const destino = await pedirDestino(await dirname(p.ruta), `${sinExtension(p.titulo)}-${t("digital.sufijo")}.pdf`);
      if (!destino) return "";
      if (destino === p.ruta && conCambios(p) && !(await confirmarPerder("firmar.perderOrganizar"))) return "";
      if (!(await confirmarSobrescribir(destino, destino === p.ruta ? clave : undefined))) return "";
      let r: api.ResultadoFirma;
      try {
        r = await api.firmarDigital(p.id, origen, campo, apariencia, destino);
      } catch (e) {
        const err = e as api.ErrorFirma;
        if (err?.tipo === "Motor" && api.comoError(err.detalle).tipo === "Certificado") return t("digital.certificadoDocumento");
        if (err?.tipo === "Motor" && api.comoError(err.detalle).tipo === "CertificadoSoloCampos") return t("errores.CertificadoSoloCampos");
        return api.mensajeErrorFirma(e, t);
      }
      if (apariencia && colocada) firmasDe(clave, (f) => firmas.quitar(f, colocada));
      setFirmandoDigital(null);
      const avisos = r.avisos.map((a) =>
        a.tipo === "TsaFallo" ? t("digital.avisoTsaFallo", { detalle: a.detalle })
        : a.tipo === "LtvSinSello" ? t("digital.avisoLtvSinSello")
        : a.tipo === "LtvIncompleto" ? t("digital.avisoLtvIncompleto", { nombres: a.detalle.join(", ") })
        : t("digital.avisoRevocado", { nombres: a.detalle.join(", ") }),
      );
      setRevelar(destino);
      setAviso([t("digital.guardado", { ruta: destino, nivel: r.nivel }), ...avisos].join(" "));
      await recargarRuta(destino);
      if (destino !== p.ruta) await abrirRuta(destino);
      setPanelDigital(true);
      return null;
    },
    [pedirDestino, confirmarPerder, confirmarSobrescribir, recargarRuta, abrirRuta],
  );

  // Las firmas digitales de un documento se comprueban al abrirlo (o al abrir el panel), una vez y sin red.
  const activaVerif = estado.pestanas.find((x) => x.clave === estado.activa);
  const idVerif = activaVerif?.estado === "lista" ? activaVerif.id : null;
  const conFirmasVerif = !!activaVerif?.info?.firmas_digitales;
  useEffect(() => {
    if (idVerif == null || (!conFirmasVerif && !panelDigital) || idVerif in verificaciones) return;
    let vivo = true;
    api
      .verificarFirmas(idVerif)
      .then((e) => vivo && setVerificaciones((v) => ({ ...v, [idVerif]: e })))
      .catch(() => vivo && setVerificaciones((v) => ({ ...v, [idVerif]: "error" })));
    return () => {
      vivo = false;
    };
  }, [idVerif, conFirmasVerif, panelDigital, verificaciones]);

  // Cerrar la ventana con cambios sin guardar: preguntar antes.
  useEffect(() => {
    let quitar: (() => void) | null = null;
    let vivo = true;
    const ventana = getCurrentWindow();
    ventana
      .onCloseRequested(async (ev) => {
        if (!estadoRef.current.pestanas.some(conCambios)) return;
        ev.preventDefault();
        const si = await confirmar({
          titulo: t("organizar.descartarTitulo"),
          texto: t("organizar.descartarVentana"),
          confirmar: t("organizar.descartar"),
          cancelar: t("organizar.cancelar"),
          peligro: true,
        });
        if (si) {
          await api.marcarCambios(false).catch(() => {});
          await ventana.destroy();
        }
      })
      .then((f) => (vivo ? (quitar = f) : f()));
    return () => {
      vivo = false;
      quitar?.();
    };
  }, [confirmar]);

  // El proceso necesita saber si hay cambios sin guardar para frenar «Salir» desde el Dock.
  const hayCambios = estado.pestanas.some(conCambios);
  useEffect(() => {
    api.marcarCambios(hayCambios).catch(() => {});
  }, [hayCambios]);
  useEffect(() => {
    let quitar: (() => void) | null = null;
    let vivo = true;
    listen("pedir-salir", () => acciones.current.salir()).then((f) => (vivo ? (quitar = f) : f()));
    return () => {
      vivo = false;
      quitar?.();
    };
  }, []);

  // Archivos desde el Finder (doble clic, «Abrir con…») y arrastrados a la ventana.
  const aPdf = convertir.aPdf;
  useEffect(() => {
    const quitar: Array<() => void> = [];
    let vivo = true;
    listen<string[]>("abrir-archivos", () => {
      api.archivosPendientes().then((rutas) => rutas.forEach(abrirRuta));
    }).then((f) => (vivo ? quitar.push(f) : f()));
    getCurrentWebview()
      .onDragDropEvent((e) => {
        if (e.payload.type !== "drop") return;
        const rutas = e.payload.paths;
        const pdfs = rutas.filter((r) => tipoArchivo(r) === "pdf");
        // Los PDF se abren; si no hay ninguno, las imágenes y documentos de oficina se convierten a PDF.
        if (pdfs.length) pdfs.forEach(abrirRuta);
        else if (rutas.some((r) => tipoArchivo(r) === "imagen" || tipoArchivo(r) === "oficina")) aPdf(rutas);
      })
      .then((f) => (vivo ? quitar.push(f) : f()));
    api.archivosPendientes().then((rutas) => rutas.forEach(abrirRuta));
    return () => {
      vivo = false;
      quitar.forEach((f) => f());
    };
  }, [abrirRuta, aPdf]);

  const irA = useCallback((clave: string, pagina: number) => {
    despachar({ tipo: "irAPagina", clave, pagina, saltar: true });
  }, []);

  // La búsqueda es de la pestaña activa: al cambiar de pestaña se cierra.
  // `busquedaSeq` invalida resultados que lleguen tarde (otra búsqueda u otra pestaña).
  const busquedaSeq = useRef(0);
  useEffect(() => {
    busquedaSeq.current++;
    setBusq(vacia);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [estado.activa]);

  const buscarEn = async (p: Pestana, haciaAtras: boolean) => {
    const consulta = busq.texto.trim();
    if (!consulta || p.id == null) return;
    if (consulta === busq.buscado) {
      const n = busq.resultados.length;
      const i = haciaAtras ? anterior(busq.actual, n) : siguiente(busq.actual, n);
      if (i < 0) return;
      setBusq((b) => ({ ...b, actual: i }));
      irA(p.clave, busq.resultados[i].page);
      return;
    }
    if (busq.buscando) return;
    const pedido = { clave: p.clave, seq: ++busquedaSeq.current };
    const sigue = () => vigente(pedido, { activa: estadoRef.current.activa, seq: busquedaSeq.current });
    setBusq((b) => ({ ...b, buscando: true }));
    try {
      const resultados = aplanar(await api.buscar(p.id, consulta));
      if (!sigue()) return;
      setBusq((b) => ({ ...b, buscando: false, buscado: consulta, resultados, actual: resultados.length ? 0 : -1 }));
      if (resultados.length) irA(p.clave, resultados[0].page);
    } catch (e) {
      if (!sigue()) return;
      setBusq((b) => ({ ...b, buscando: false }));
      setAviso(t(`errores.${api.comoError(e).tipo}`));
    }
  };

  // Menú de la app (con sus atajos). Las acciones leen el estado más reciente por referencia.
  const pestanaActiva = () => estadoRef.current.pestanas.find((x) => x.clave === estadoRef.current.activa);
  const conZoom = (f: (p: Pestana) => number) => {
    const p = pestanaActiva();
    if (p?.estado === "lista") despachar({ tipo: "zoom", clave: p.clave, zoom: f(p) });
  };
  /** Convierte un PDF abierto a Word, imágenes o texto. */
  const convertirDoc = (doc: DocConvertir, a: "aWord" | "aImagenes" | "aTexto") =>
    a === "aWord" ? convertir.aWord(doc) : a === "aImagenes" ? convertir.aImagenes(doc) : convertir.aTexto(doc);
  /** Desde el menú: el documento activo; si no hay, se pide un PDF (como en la pantalla de inicio). */
  const convertirDesdeMenu = (a: "aWord" | "aImagenes" | "aTexto") => {
    const doc = docConvertir(pestanaActiva());
    if (doc) convertirDoc(doc, a);
    else usarHerramienta(a);
  };
  /** Herramientas de la pantalla de inicio. Las que trabajan sobre un documento piden uno y siguen al abrirse. */
  const usarHerramienta = async (id: IdHerramienta) => {
    if (id === "abrir") return abrirDialogo();
    if (id === "juntar") return juntar();
    if (id === "aPdf") return convertir.aPdf();
    if ((id === "aWord" || id === "aImagenes" || id === "aTexto") && convertir.ocupado) {
      setRevelar(null);
      return setAviso(t("convertir.error.Ocupado"));
    }
    const elegido = await open({ multiple: false, filters: [{ name: "PDF", extensions: ["pdf"] }] });
    if (typeof elegido !== "string") return;
    const clave = await abrirRuta(elegido);
    setPendiente({ clave, accion: id });
  };

  const abrirReciente = async (ruta: string) => {
    if (!(await api.existe(ruta).catch(() => true))) {
      setRecientes((r) => quitarReciente(r, ruta));
      setRevelar(null);
      setAviso(t("inicio.noEsta", { nombre: ruta.split(/[\\/]/).pop() ?? ruta }));
      return;
    }
    await abrirRuta(ruta);
  };

  // Cuando el documento elegido desde una herramienta está listo (o falló), se hace lo pedido.
  useEffect(() => {
    if (!pendiente) return;
    const p = estado.pestanas.find((x) => x.clave === pendiente.clave);
    if (!p || p.estado === "error") return setPendiente(null);
    if (p.estado !== "lista" || p.id == null) return; // abriendo o esperando la contraseña
    setPendiente(null);
    if (pendiente.accion === "imprimir") {
      imprimirPestana(p);
      return;
    }
    if (pendiente.accion === "firmaDigital") {
      irACinta(p.clave, "firmar");
      setFirmandoDigital(p.clave);
      return;
    }
    if (pendiente.accion === "firmaDibujada" || pendiente.accion === "timbre") {
      irACinta(p.clave, "firmar");
      if (pendiente.accion === "firmaDibujada") setDibujando(true);
      else importarFirma();
      return;
    }
    if (pendiente.accion === "aWord" || pendiente.accion === "aImagenes" || pendiente.accion === "aTexto") {
      irACinta(p.clave, "convertir");
      const doc = docConvertir(p);
      if (doc) convertirDoc(doc, pendiente.accion);
      return;
    }
    if (pendiente.accion === "editarTexto" || pendiente.accion === "agregarTexto" || pendiente.accion === "anotar") {
      irACinta(p.clave, "editar");
      const h: ed.Herramienta = pendiente.accion === "anotar" ? "resaltar" : pendiente.accion;
      // Si el documento no lo permite, en lugar de la pista se dice por qué.
      const motivo = p.info ? ed.motivoBloqueo(p.info, h) : null;
      if (p.info && !motivo) setHerramientaEditar(h);
      setRevelar(null);
      setAviso(t(motivo ?? `inicio.pista.${pendiente.accion}`));
      return;
    }
    despachar({ tipo: "organizar", clave: p.clave });
    if (pendiente.accion === "separar") setSeparando(p.clave);
    else if (pendiente.accion === "extraer" || pendiente.accion === "rotar" || pendiente.accion === "organizar") {
      setRevelar(null);
      setAviso(t(`inicio.pista.${pendiente.accion}`));
    }
  }, [pendiente, estado.pestanas, imprimirPestana, irACinta, importarFirma]);

  /** En un campo de texto, deshace el texto; en el organizador, los cambios de páginas. */
  const deshacerORehacer = (que: "undo" | "redo") => {
    const el = document.activeElement;
    // Solo los campos de texto deshacen su texto; una casilla o un botón con el foco no se quedan con ⌘Z.
    const deTexto = el instanceof HTMLInputElement && !["checkbox", "radio", "range", "button", "submit", "color", "file"].includes(el.type);
    if (deTexto || el instanceof HTMLTextAreaElement) {
      document.execCommand(que);
      return;
    }
    const p = pestanaActiva();
    if (p?.modo === "organizar") recetaDe(p.clave, que === "undo" ? deshacer : rehacer);
    else if (p?.modo === "firmar") firmasDe(p.clave, que === "undo" ? firmas.deshacer : firmas.rehacer);
    else if (p?.modo === "editar") editarDe(p.clave, que === "undo" ? ed.deshacer : ed.rehacer);
  };
  const acciones = useRef<Record<IdMenu, () => void>>(null!);
  acciones.current = {
    acerca: () => setAcercaDe(true),
    buscarActualizaciones: () => actualizar.buscarAMano(),
    idiomaSistema: () => elegirIdioma("sistema"),
    idiomaEs: () => elegirIdioma("es"),
    idiomaEn: () => elegirIdioma("en"),
    abrir: () => abrirDialogo(),
    juntar: () => juntar(),
    guardarComo: () => {
      const p = pestanaActiva();
      if (p?.estado !== "lista") return;
      if (p.modo === "firmar") guardarFirmado(p.clave);
      else if (p.modo === "editar") guardarEditado(p.clave);
      else guardar(p.clave, false);
    },
    // Pestañas de la cinta. Organizar y Firmar alternan con Inicio (como el ⌥⌘O de la etapa 2).
    cintaInicio: () => {
      const p = pestanaActiva();
      if (p) irACinta(p.clave, "inicio");
    },
    organizar: () => {
      const p = pestanaActiva();
      if (p) irACinta(p.clave, p.modo === "organizar" ? "inicio" : "organizar");
    },
    cintaFirmar: () => {
      const p = pestanaActiva();
      if (p) irACinta(p.clave, p.modo === "firmar" ? "inicio" : "firmar");
    },
    cintaEditar: () => {
      const p = pestanaActiva();
      if (p) irACinta(p.clave, p.modo === "editar" ? "inicio" : "editar");
    },
    cintaConvertir: () => {
      const p = pestanaActiva();
      if (p) irACinta(p.clave, p.modo === "leer" && cintaRef.current === "convertir" ? "inicio" : "convertir");
    },
    convertirWord: () => convertirDesdeMenu("aWord"),
    convertirImagenes: () => convertirDesdeMenu("aImagenes"),
    convertirTexto: () => convertirDesdeMenu("aTexto"),
    convertirAPdf: () => convertir.aPdf(),
    ...(Object.fromEntries(
      (["agregarTexto", "editarTexto", "tapar", "resaltar", "subrayar", "tachar", "rectangulo", "linea", "flecha", "lapiz", "nota"] as const).map((h) => [
        h,
        () => {
          const p = pestanaActiva();
          if (p?.estado === "lista") elegirHerramienta(p.clave, h, false);
        },
      ]),
    ) as Record<ed.Herramienta, () => void>),
    guardarEditado: () => {
      const p = pestanaActiva();
      if (p) guardarEditado(p.clave);
    },
    dibujarFirma: () => {
      const p = pestanaActiva();
      if (p) irACinta(p.clave, "firmar");
      setDibujando(true);
    },
    importarFirma: () => {
      const p = pestanaActiva();
      if (p) irACinta(p.clave, "firmar");
      importarFirma();
    },
    lugaresFirma: () => {
      const p = pestanaActiva();
      if (p) irACinta(p.clave, "firmar");
      setMostrarLugares((m) => !m);
    },
    guardarFirmado: () => {
      const p = pestanaActiva();
      if (p) guardarFirmado(p.clave);
    },
    firmaDigital: () => {
      const p = pestanaActiva();
      if (p?.estado === "lista" && p.id != null) setFirmandoDigital(p.clave);
    },
    verificarFirmas: () => setPanelDigital((x) => !x),
    salir: async () => {
      if (estadoRef.current.pestanas.some(conCambios)) {
        const si = await confirmar({
          titulo: t("organizar.descartarTitulo"),
          texto: t("organizar.descartarVentana"),
          confirmar: t("organizar.descartar"),
          cancelar: t("organizar.cancelar"),
          peligro: true,
        });
        // Cancelar también libera el pedido pendiente del proceso (si vino del Dock).
        if (!si) return void api.marcarCambios(true).catch(() => {});
      }
      await api.marcarCambios(false).catch(() => {});
      await getCurrentWindow().destroy();
    },
    deshacer: () => deshacerORehacer("undo"),
    rehacer: () => deshacerORehacer("redo"),
    imprimir: () => {
      const p = pestanaActiva();
      if (p) imprimirPestana(p);
    },
    cerrar: () => {
      const p = pestanaActiva();
      if (p) cerrar(p.clave);
    },
    buscar: () => pestanaActiva()?.modo === "leer" && pestanaActiva()?.estado === "lista" && setBusq((b) => ({ ...b, abierta: true })),
    acercar: () => conZoom((p) => acercar(p.zoom)),
    alejar: () => conZoom((p) => alejar(p.zoom)),
    ajustar: () => conZoom((p) => ajustarAncho(anchoVisor.current, p.info!.pages[p.pagina].width)),
    lateral: () => setLateral((l) => !l),
  };
  // El menú se vuelve a armar al elegir otro idioma (para marcar el elegido).
  useEffect(() => {
    const proxy = Object.fromEntries(
      (Object.keys(acciones.current) as IdMenu[]).map((id) => [id, () => acciones.current[id]()]),
    ) as Record<IdMenu, () => void>;
    instalarMenu(proxy, prefIdioma).catch((e) => console.error("menú", e));
  }, [prefIdioma, vueltaMenu]);
  useEffect(() => {
    if (plataforma() === "windows") return escucharAtajos(definicionMenu(t, "sistema", false), (id) => acciones.current[id]());
  }, []);
  useEffect(() => {
    // En teclados de EE. UU. «⌘+» es ⌘= (el menú usa la tecla +).
    const alTeclear = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === "=") {
        e.preventDefault();
        acciones.current.acercar();
      }
    };
    window.addEventListener("keydown", alTeclear);
    return () => window.removeEventListener("keydown", alTeclear);
  }, []);

  // ── Cinta ────────────────────────────────────────────────────────────────────────────────────────────

  const estadoCinta = (p: Pestana): EstadoHerramientas => {
    const o = p.organizar;
    const sinSel = !o?.seleccion.length;
    const sinFirmas = !p.firmar?.colocadas.length;
    return {
      miniaturas: { activa: lateral },
      buscar: { deshabilitada: p.id == null },
      rotarIzq: { deshabilitada: sinSel },
      rotarDer: { deshabilitada: sinSel },
      borrar: { deshabilitada: sinSel },
      extraer: { deshabilitada: sinSel },
      separar: { deshabilitada: !o?.paginas.length },
      guardar: { deshabilitada: !o?.paginas.length },
      deshacer: { deshabilitada: !o?.pasado.length },
      rehacer: { deshabilitada: !o?.futuro.length },
      colocar: { activa: colocando },
      lugares: { activa: mostrarLugares },
      quitarTodas: { deshabilitada: sinFirmas },
      deshacerFirmas: { deshabilitada: !p.firmar?.pasado.length },
      rehacerFirmas: { deshabilitada: !p.firmar?.futuro.length },
      guardarFirmado: { deshabilitada: sinFirmas },
      verificarFirmas: { activa: panelDigital },
      firmaDigital: { deshabilitada: p.id == null },
      aWord: { deshabilitada: p.id == null || convertir.ocupado },
      aImagenes: { deshabilitada: p.id == null || convertir.ocupado },
      aTexto: { deshabilitada: p.id == null || convertir.ocupado },
      aPdf: { deshabilitada: convertir.ocupado },
      ...estadoEditar(p),
    };
  };

  /** Herramientas de Editar: la elegida, las que no se pueden usar con este documento y deshacer/guardar. */
  const estadoEditar = (p: Pestana): EstadoHerramientas => {
    const perm = p.info ? ed.permisos(p.info) : { contenido: "restringido", marcas: "restringido" };
    const r: EstadoHerramientas = {};
    for (const h of [...ed.HERRAMIENTAS_CONTENIDO, ...ed.HERRAMIENTAS_MARCA]) {
      const no = ed.HERRAMIENTAS_CONTENIDO.includes(h) ? perm.contenido : perm.marcas;
      r[h] = { deshabilitada: !!no, activa: !no && herramientaEditar === h };
    }
    r.deshacerEdicion = { deshabilitada: !p.editar?.pasado.length };
    r.rehacerEdicion = { deshabilitada: !p.editar?.futuro.length };
    r.guardarEditado = { deshabilitada: !p.editar || !ed.hayCambios(p.editar) };
    return r;
  };

  const usarCinta = (p: Pestana, h: IdHerramientaCinta) => {
    const a = acciones.current;
    const c = p.clave;
    switch (h) {
      case "abrir": return a.abrir();
      case "guardarComo": return a.guardarComo();
      case "imprimir": return a.imprimir();
      case "buscar":
        if (p.modo !== "leer") irACinta(c, "inicio");
        return setBusq((b) => ({ ...b, abierta: true }));
      case "alejar": return a.alejar();
      case "acercar": return a.acercar();
      case "ajustar": return a.ajustar();
      case "miniaturas": return a.lateral();
      case "rotarIzq": return recetaDe(c, (o) => rotar(o, -90));
      case "rotarDer": return recetaDe(c, (o) => rotar(o, 90));
      case "borrar": return recetaDe(c, borrar);
      case "insertar": return insertarPdf(c);
      case "extraer": return guardar(c, true);
      case "separar": return setSeparando(c);
      case "juntar": return juntar();
      case "deshacer": return recetaDe(c, deshacer);
      case "rehacer": return recetaDe(c, rehacer);
      case "guardar": return guardar(c, false);
      case "colocar":
        if (!firmaElegida) return setDibujando(true);
        return setColocando((x) => !x);
      case "dibujar": return setDibujando(true);
      case "importar": return importarFirma();
      case "lugares": return setMostrarLugares((m) => !m);
      case "quitarTodas": return firmasDe(c, firmas.quitarTodas);
      case "deshacerFirmas": return firmasDe(c, firmas.deshacer);
      case "rehacerFirmas": return firmasDe(c, firmas.rehacer);
      case "iniciales":
        if (!firmaElegida) return setDibujando(true);
        return setPoniendoIniciales(true);
      case "guardarFirmado": return guardarFirmado(c);
      case "verificarFirmas": return setPanelDigital((x) => !x);
      case "firmaDigital": return setFirmandoDigital(c);
      case "agregarTexto":
      case "editarTexto":
      case "tapar":
      case "resaltar":
      case "subrayar":
      case "tachar":
      case "rectangulo":
      case "linea":
      case "flecha":
      case "lapiz":
      case "nota":
        return elegirHerramienta(c, h, true);
      case "deshacerEdicion": return editarDe(c, ed.deshacer);
      case "rehacerEdicion": return editarDe(c, ed.rehacer);
      case "guardarEditado": return guardarEditado(c);
      case "aWord":
      case "aImagenes":
      case "aTexto": {
        const doc = docConvertir(p);
        return doc ? convertirDoc(doc, h) : undefined;
      }
      case "aPdf": return convertir.aPdf();
    }
  };

  /** Controles propios de cada pestaña de la cinta, al final de la fila de herramientas. */
  const extraCinta = (p: Pestana) => {
    if (p.modo === "organizar" && p.organizar) {
      const o = p.organizar;
      return (
        <span className="tenue" aria-live="polite">
          {o.seleccion.length > 0 ? t("organizar.seleccionadas", { n: o.seleccion.length, total: o.paginas.length }) : t("organizar.total", { total: o.paginas.length })}
        </span>
      );
    }
    if (!p.info) return null;
    return (
      <>
        <div className="grupo-pagina">
          <label>
            <span className="solo-lector">{t("barra.pagina")}</span>
            <input
              key={`${p.clave}-${p.pagina}`}
              className="campo-pagina"
              defaultValue={p.pagina + 1}
              inputMode="numeric"
              onKeyDown={(e) => {
                if (e.key === "Enter") irA(p.clave, Number(e.currentTarget.value) - 1 || 0);
              }}
            />
          </label>
          <span>{t("barra.de", { total: p.info.page_count })}</span>
        </div>
        <span className="zoom-valor">{Math.round(p.zoom * 100)} %</span>
      </>
    );
  };

  /** Barra de propiedades: la firma seleccionada o los valores para la próxima. */
  const propiedadesFirma = (p: Pestana) => {
    const f = p.firmar!;
    const sel = f.colocadas.find((c) => c.clave === f.seleccion);
    const tam = sel ? p.info!.pages[sel.pagina] : null;
    const fecha = fechaDe(p);
    // El formato y la posición de la fecha son del documento (se deshacen) y quedan como preferencia.
    const conFecha = (cambio: Partial<firmas.FechaDoc>) => {
      firmasDe(p.clave, (x) => firmas.conFormatoFecha(x, { ...fecha, ...cambio }, { formato: prefFirma.formato, lado: prefFirma.lado }));
      setPrefFirma((v) => ({ ...v, ...cambio }));
    };
    return {
      seleccionada: !!sel,
      ancho: sel ? sel.caja.ancho : prefFirma.ancho,
      fecha: sel ? sel.fecha : prefFirma.fecha,
      formato: fecha.formato,
      onAncho: (pt: number) =>
        sel && tam
          ? firmasDe(p.clave, (x) => firmas.actualizar(x, sel.clave, escalar(sel.caja, pt, tam, sel.rotacion)))
          : setPrefFirma((v) => ({ ...v, ancho: pt })),
      onFecha: (si: boolean) => (sel ? firmasDe(p.clave, (x) => firmas.conFecha(x, sel.clave, si)) : setPrefFirma((v) => ({ ...v, fecha: si }))),
      lado: fecha.lado,
      onFormato: (formato: FormatoFecha) => conFecha({ formato }),
      onLado: (lado: LadoFecha) => conFecha({ lado }),
      onQuitar: sel ? () => firmasDe(p.clave, (x) => firmas.quitar(x, sel.clave)) : undefined,
      rotacion: sel?.rotacion,
      onGirar:
        sel && tam ? (g: number) => firmasDe(p.clave, (x) => firmas.girar(x, sel.clave, g, girarCaja(sel.caja, g, tam))) : undefined,
    };
  };

  /** La herramienta elegida, si se puede usar con este documento (la elección es común a todas las pestañas). */
  const herramientaPara = (info: api.DocInfo): ed.Herramienta | null => {
    const h = herramientaEditar;
    if (!h) return null;
    const perm = ed.permisos(info);
    return (ed.HERRAMIENTAS_CONTENIDO.includes(h) ? perm.contenido : perm.marcas) ? null : h;
  };

  /** Barra de propiedades de Editar: el elemento seleccionado o lo próximo de la herramienta elegida. */
  const propiedadesEditar = (p: Pestana): { objetivo: Objetivo; seleccionado: boolean; onQuitar?: () => void } => {
    const f = p.editar!;
    const c = p.clave;
    const sel = f.elementos.find((e) => e.clave === f.seleccion);
    const h = herramientaPara(p.info!);
    const nombreFamilia = (x: api.Familia) => t(`editar.familias.${x}`);
    if (sel) {
      const onQuitar = () => editarDe(c, (x) => ed.quitar(x, sel.clave));
      if (sel.tipo === "texto" || sel.tipo === "bloque") {
        const avisos: string[] = [];
        const letra = avisoLetra(sel);
        if (sel.tipo === "bloque" && letra) {
          const familia = nombreFamilia(sel.bloque.familia);
          avisos.push(letra.tipo === "noSirve" ? t("editar.letraNoSirve", { familia }) : t("editar.letraFaltan", { letras: letra.letras, familia }));
        }
        const perdidas = sinLetra(sel.texto, sel.estilo.familia, sel.tipo === "bloque" ? sel.bloque.disponibles : null);
        if (perdidas) avisos.push(t("editar.signos", { letras: [...perdidas].join(" ") }));
        return {
          seleccionado: true,
          onQuitar,
          objetivo: {
            tipo: "texto",
            estilo: sel.estilo,
            conOriginal: sel.tipo === "bloque",
            aviso: avisos.join(" ") || null,
            onEstilo: (cambio, grupo) => editarDe(c, (x) => ed.conEstilo(x, sel.clave, cambio, grupo ?? null)),
          },
        };
      }
      if (sel.tipo === "tapa") {
        return {
          seleccionado: true,
          onQuitar,
          objetivo: {
            tipo: "tapa",
            color: sel.color,
            borrar: sel.borrar,
            onTapa: ({ color, borrar }, grupo) =>
              editarDe(c, (x) => ed.conTapa(x, sel.clave, { ...(color ? { color } : {}), ...(borrar !== undefined ? { borrar } : {}) }, grupo ?? null)),
          },
        };
      }
      const m = sel.marca;
      return {
        seleccionado: true,
        onQuitar,
        objetivo: {
          tipo: "marca",
          color: m.color,
          grosor: "grosor" in m ? m.grosor : undefined,
          opacidad: "opacidad" in m ? m.opacidad : undefined,
          flecha: m.tipo === "linea" ? m.flecha : undefined,
          onMarca: (cambio, grupo) => editarDe(c, (x) => ed.conMarca(x, sel.clave, cambio, grupo ?? null)),
        },
      };
    }
    if (h === "agregarTexto") {
      return {
        seleccionado: false,
        objetivo: { tipo: "texto", estilo: prefEditar.estilo, conOriginal: false, aviso: null, onEstilo: (cambio) => setPrefEditar((v) => ({ ...v, estilo: { ...v.estilo, ...cambio } })) },
      };
    }
    if (h === "tapar") {
      return {
        seleccionado: false,
        objetivo: { tipo: "tapa", ...prefEditar.tapa, onTapa: (cambio) => setPrefEditar((v) => ({ ...v, tapa: { ...v.tapa, ...cambio } })) },
      };
    }
    if (h && h !== "editarTexto") {
      const pm = prefEditar.marcas[h];
      const conGrosor = h === "rectangulo" || h === "linea" || h === "flecha" || h === "lapiz";
      return {
        seleccionado: false,
        objetivo: {
          tipo: "marca",
          color: pm.color,
          grosor: conGrosor ? pm.grosor : undefined,
          opacidad: h === "nota" ? undefined : pm.opacidad,
          onMarca: ({ flecha: _, ...cambio }) => setPrefEditar((v) => ({ ...v, marcas: { ...v.marcas, [h]: { ...v.marcas[h], ...cambio } } })),
        },
      };
    }
    return { seleccionado: false, objetivo: { tipo: "nada", pista: t(h === "editarTexto" ? "editar.pistaEditarTexto" : "editar.pista") } };
  };

  // Teclado en Editar: ⌫ quita lo seleccionado, ↩ lo escribe, flechas lo mueven (⇧: 10 pt), Esc deselecciona y
  // después suelta la herramienta. Mientras se escribe, las teclas son del área de texto.
  useEffect(() => {
    const alTeclear = (e: KeyboardEvent) => {
      const p = estadoRef.current.pestanas.find((x) => x.clave === estadoRef.current.activa);
      if (p?.modo !== "editar" || !p.editar || !p.info) return;
      const el = document.activeElement;
      if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement) return;
      if (document.querySelector(".fondo-dialogo")) return;
      const f = p.editar;
      const sel = f.elementos.find((x) => x.clave === f.seleccion);
      if (e.key === "Escape") {
        if (f.seleccion || f.editando) editarDe(p.clave, (x) => ed.seleccionar(x, null));
        else setHerramientaEditar(null);
        return;
      }
      if (!sel || e.metaKey || e.ctrlKey || e.altKey) return;
      // ↩, ⌫ y flechas son de la página solo si el foco está en ella (no en un botón de la cinta o de la barra).
      if (el && el !== document.body && !el.closest(".capa-editar, .visor")) return;
      if (e.key === "Backspace" || e.key === "Delete") {
        e.preventDefault();
        // Mientras se escribe, ⌫ no borra el cuadro entero (el foco salió del área de texto).
        if (f.editando) return;
        editarDe(p.clave, (x) => ed.quitar(x, sel.clave));
        return;
      }
      if (e.key === "Enter") {
        e.preventDefault();
        editarDe(p.clave, (x) => ed.editarElemento(x, sel.clave));
        return;
      }
      const paso = e.shiftKey ? 10 : 1;
      const d: Record<string, [number, number]> = { ArrowLeft: [-paso, 0], ArrowRight: [paso, 0], ArrowUp: [0, -paso], ArrowDown: [0, paso] };
      if (d[e.key]) {
        e.preventDefault();
        const tam = p.info.pages[ed.paginaDe(sel)];
        // Las flechas seguidas sobre el mismo elemento se deshacen juntas.
        editarDe(p.clave, (x) => ed.mover(x, sel.clave, d[e.key][0], d[e.key][1], tam, `teclas-${sel.clave}`));
      }
    };
    window.addEventListener("keydown", alTeclear);
    return () => window.removeEventListener("keydown", alTeclear);
  }, []);

  // Teclado en Firmar: ⌫ quita la firma seleccionada, flechas la mueven (⇧: 10 pt), Esc cancela o deselecciona.
  useEffect(() => {
    const alTeclear = (e: KeyboardEvent) => {
      const p = estadoRef.current.pestanas.find((x) => x.clave === estadoRef.current.activa);
      if (p?.modo !== "firmar" || !p.firmar || !p.info) return;
      const el = document.activeElement;
      if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement || el instanceof HTMLSelectElement) return;
      if (document.querySelector(".fondo-dialogo")) return;
      const sel = p.firmar.colocadas.find((c) => c.clave === p.firmar!.seleccion);
      if (e.key === "Escape") {
        setColocando(false);
        firmasDe(p.clave, (x) => firmas.seleccionar(x, null));
        return;
      }
      if (!sel) return;
      if (e.key === "Backspace" || e.key === "Delete") {
        e.preventDefault();
        firmasDe(p.clave, (x) => firmas.quitar(x, sel.clave));
        return;
      }
      const tam = p.info.pages[sel.pagina];
      // R gira 90° a la derecha y ⇧R a la izquierda (como en Organizar).
      if ((e.key === "r" || e.key === "R") && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        const g = sel.rotacion + (e.shiftKey ? -90 : 90);
        firmasDe(p.clave, (x) => firmas.girar(x, sel.clave, g, girarCaja(sel.caja, g, tam)));
        return;
      }
      const paso = e.shiftKey ? 10 : 1;
      const d: Record<string, [number, number]> = { ArrowLeft: [-paso, 0], ArrowRight: [paso, 0], ArrowUp: [0, -paso], ArrowDown: [0, paso] };
      if (d[e.key]) {
        e.preventDefault();
        const caja: Caja = mover(sel.caja, d[e.key][0], d[e.key][1], tam, sel.rotacion);
        // Las flechas seguidas sobre la misma firma se deshacen juntas.
        firmasDe(p.clave, (x) => firmas.actualizar(x, sel.clave, caja, `teclas-${sel.clave}`));
      }
    };
    window.addEventListener("keydown", alTeclear);
    return () => window.removeEventListener("keydown", alTeclear);
  }, []);

  return (
    <div className="app">
      <header className="barra">
        <button className="principal" onClick={abrirDialogo} title={t("barra.abrirAyuda")}>
          {t("barra.abrir")}
        </button>
        <button onClick={juntar} title={t("barra.juntarAyuda")}>
          {t("barra.juntar")}
        </button>
      </header>

      <BarraPestanas pestanas={estado.pestanas} activa={estado.activa} onActivar={(c) => despachar({ tipo: "activar", clave: c })} onCerrar={cerrar} onInicio={() => despachar({ tipo: "inicio" })} />

      {aviso && (
        <div className="aviso" role="alert">
          <span>{aviso}</span>
          <span className="aviso-acciones">
            {revelar && <button onClick={() => revealItemInDir(revelar).catch(() => {})}>{t("separar.mostrar")}</button>}
            <button
              onClick={() => {
                setAviso(null);
                setRevelar(null);
              }}
              aria-label={t("contrasena.cancelar")}
            >
              ×
            </button>
          </span>
        </div>
      )}

      {activa?.estado === "lista" && (
        <Cinta
          pestana={activa.modo === "leer" && cinta === "convertir" ? "convertir" : pestanaDeModo(activa.modo)}
          deshabilitadas={activa.id == null ? ["inicio", "firmar", "editar", "convertir"] : []}
          onPestana={(destino) => irACinta(activa.clave, destino)}
          estado={estadoCinta(activa)}
          onHerramienta={(h) => usarCinta(activa, h)}
          extra={extraCinta(activa)}
        />
      )}
      {activa?.estado === "lista" && activa.modo === "firmar" && activa.firmar && activa.info && (
        <>
          <BarraPropiedades {...propiedadesFirma(activa)} />
          {colocando && (
            <div className="aviso-firmar" role="status">
              {t("firmar.colocando")}
            </div>
          )}
          {activa.info.firmas_digitales && (
            <div className="aviso-firmar" role="note">
              {t("firmar.avisoDigitalTexto")}
            </div>
          )}
          {activa.id != null && fuentes[activa.id]?.cifrado && (
            <div className="aviso-firmar" role="note">
              {t("firmar.cifrado")}
            </div>
          )}
        </>
      )}

      {activa?.estado === "lista" && activa.modo === "editar" && activa.editar && activa.info && (() => {
        const perm = ed.permisos(activa.info);
        const avisos = [
          perm.contenido === "firmado" && t(perm.marcas === "certificado" ? "editar.avisoFirmadoSinMarcas" : perm.marcas ? "editar.avisoFirmadoBreve" : "editar.avisoFirmado"),
          perm.contenido === "restringido" && t("editar.avisoRestringido"),
          perm.marcas === "certificado" && perm.contenido !== "firmado" && t("editar.avisoCertificado"),
          perm.marcas === "restringido" && t("editar.avisoSinAnotar"),
          activa.id != null && fuentes[activa.id]?.cifrado && t("editar.cifrado"),
        ].filter((x): x is string => !!x);
        return (
          <>
            <BarraEditar {...propiedadesEditar(activa)} />
            {avisos.map((a) => (
              <div key={a} className="aviso-firmar" role="note">
                {a}
              </div>
            ))}
          </>
        );
      })()}

      {activa?.estado === "lista" && activa.info?.firmas_digitales && activa.id != null && !panelDigital && (
        <AvisoFirmado estados={verificaciones[activa.id] ?? null} onVer={() => setPanelDigital(true)} />
      )}

      <main className="cuerpo">
        {!activa && (
          <Inicio
            recientes={recientes}
            onHerramienta={usarHerramienta}
            desactivadas={convertir.ocupado ? ["aWord", "aImagenes", "aTexto", "aPdf"] : []}
            onAbrirReciente={abrirReciente}
            onQuitarReciente={(r) => setRecientes((l) => quitarReciente(l, r))}
            onVaciarRecientes={() => setRecientes([])}
          />
        )}
        {activa?.estado === "cargando" && (
          <div className="vacio" role="status">
            <span className="girando" aria-hidden="true" />
            <p>{t("cargando", { nombre: activa.titulo })}</p>
          </div>
        )}
        {activa?.estado === "error" && (
          <div className="vacio" role="alert">
            <h1>{t("errores.titulo", { nombre: activa.titulo })}</h1>
            <p>{t(`errores.${activa.error?.tipo ?? "Internal"}`)}</p>
            <button onClick={() => cerrar(activa.clave)}>{t("errores.cerrar")}</button>
          </div>
        )}
        {activa?.estado === "bloqueada" && activa.id != null && (
          <DialogoContrasena
            key={activa.clave}
            nombre={activa.titulo}
            onProbar={async (c) => {
              try {
                const ok = await api.desbloquear(activa.id!, c);
                if (ok) {
                  contrasenas.current.set(activa.clave, c);
                  await cargarInfo(activa.clave, activa.id!);
                }
                return ok;
              } catch (e) {
                despachar({ tipo: "error", clave: activa.clave, error: api.comoError(e) });
                return true;
              }
            }}
            onCancelar={() => cerrar(activa.clave)}
          />
        )}
        {activa?.estado === "lista" && activa.modo === "organizar" && activa.organizar && (
          <div className="columna-visor">
            <Organizador
              key={activa.clave}
              organizar={activa.organizar}
              fuentes={fuentes}
              principal={activa.id}
              onCambiar={(o) => despachar({ tipo: "receta", clave: activa.clave, organizar: o })}
            />
          </div>
        )}
        {activa?.estado === "lista" && activa.modo === "firmar" && activa.info && activa.id != null && activa.firmar && (
          <>
            {lateral && (
              <PanelFirmas
                biblioteca={biblioteca}
                activa={firmaElegida?.id ?? null}
                lugares={mostrarLugares ? detectados.todos(lugares[activa.id] ?? detectados.nuevos(0)) : null}
                buscando={lugares[activa.id] && !detectados.completo(lugares[activa.id]) ? { hechas: detectados.analizadas(lugares[activa.id]), total: activa.info.page_count } : null}
                onElegir={setFirmaActiva}
                onRenombrar={async (id, nombre) => {
                  try {
                    const f = await api.firmasRenombrar(id, nombre);
                    setBiblioteca((b) => b.map((x) => (x.id === id ? f : x)));
                  } catch (e) {
                    setAviso(t("firmar.errorBiblioteca", { motivo: api.mensajeError(api.comoError(e), t) }));
                  }
                }}
                onBorrar={borrarDeBiblioteca}
                onDibujar={() => setDibujando(true)}
                onImportar={importarFirma}
                onIrALugar={(l) => irA(activa.clave, l.pagina)}
              />
            )}
            <div className="columna-visor">
              <Visor
                key={activa.clave}
                capa={(n) => (
                  <CapaFirmas
                    pagina={n}
                    tam={activa.info!.pages[n]}
                    zoom={activa.zoom}
                    lugares={mostrarLugares && lugares[activa.id!] ? detectados.de(lugares[activa.id!], n) : []}
                    colocadas={activa.firmar!.colocadas.filter((c) => c.pagina === n)}
                    seleccion={activa.firmar!.seleccion}
                    biblioteca={biblioteca}
                    fecha={formatearFecha(new Date(), fechaDe(activa).formato, idioma)}
                    tamanoFecha={TAMANO_FECHA}
                    ladoFecha={fechaDe(activa).lado}
                    colocando={colocando}
                    onLugar={(l) => firmarEnLugar(activa.clave, l)}
                    onPunto={(pagina, x, y) => {
                      setColocando(false);
                      if (firmaElegida) colocarFirma(activa.clave, firmaElegida, pagina, { x, y });
                    }}
                    onSeleccionar={(c) => firmasDe(activa.clave, (f) => firmas.seleccionar(f, c))}
                    onCaja={(c, caja, grupo) => firmasDe(activa.clave, (f) => firmas.actualizar(f, c, caja, grupo))}
                    onGirar={(c, g, caja, grupo) => firmasDe(activa.clave, (f) => firmas.girar(f, c, g, caja, grupo))}
                    onQuitar={(c) => firmasDe(activa.clave, (f) => firmas.quitar(f, c))}
                  />
                )}
                id={activa.id}
                paginas={activa.info.pages}
                zoom={activa.zoom}
                salto={{ pagina: activa.pagina, seq: activa.salto }}
                onAncho={(a) => (anchoVisor.current = a)}
                onPaginaVisible={(n) => n !== activa.pagina && despachar({ tipo: "irAPagina", clave: activa.clave, pagina: n })}
              />
            </div>
          </>
        )}
        {activa?.estado === "lista" && activa.modo === "editar" && activa.info && activa.id != null && activa.editar && (() => {
          const id = activa.id;
          const f = activa.editar;
          const perm = ed.permisos(activa.info);
          return (
            <>
              {lateral && (
                <aside className="lateral">
                  <Miniaturas id={id} paginas={activa.info.pages} actual={activa.pagina} onIr={(n) => irA(activa.clave, n)} />
                </aside>
              )}
              <div className="columna-visor">
                <Visor
                  key={activa.clave}
                  capa={(n) => (
                    <CapaEditar
                      id={id}
                      pagina={n}
                      tam={activa.info!.pages[n]}
                      zoom={activa.zoom}
                      herramienta={herramientaPara(activa.info!)}
                      elementos={f.elementos.filter((e) => ed.paginaDe(e) === n)}
                      seleccion={f.seleccion}
                      editando={f.editando}
                      bloques={bloques[`${id}:${n}`]}
                      contenido={!perm.contenido}
                      pref={prefEditar}
                      onPedirBloques={(pagina) => pedirBloques(id, pagina)}
                      cambiar={(g) => editarDe(activa.clave, g)}
                      onUsada={() => setHerramientaEditar(null)}
                    />
                  )}
                  id={id}
                  paginas={activa.info.pages}
                  zoom={activa.zoom}
                  salto={{ pagina: activa.pagina, seq: activa.salto }}
                  onAncho={(a) => (anchoVisor.current = a)}
                  onPaginaVisible={(n) => n !== activa.pagina && despachar({ tipo: "irAPagina", clave: activa.clave, pagina: n })}
                />
              </div>
            </>
          );
        })()}
        {activa?.estado === "lista" && activa.modo === "leer" && activa.info && activa.id != null && (
          <>
            {lateral && (
              <aside className="lateral">
                {(indices[activa.clave]?.length ?? 0) > 0 && (
                  <div className="lateral-pestanas" role="tablist">
                    <button role="tab" aria-selected={panel === "paginas"} onClick={() => setPanel("paginas")}>
                      {t("lateral.miniaturas")}
                    </button>
                    <button role="tab" aria-selected={panel === "indice"} onClick={() => setPanel("indice")}>
                      {t("lateral.indice")}
                    </button>
                  </div>
                )}
                {panel === "indice" && (indices[activa.clave]?.length ?? 0) > 0 ? (
                  <PanelIndice items={indices[activa.clave]} onIr={(n) => irA(activa.clave, n)} />
                ) : (
                  <Miniaturas id={activa.id} paginas={activa.info.pages} actual={activa.pagina} onIr={(n) => irA(activa.clave, n)} />
                )}
              </aside>
            )}
            <div className="columna-visor">
            {busq.abierta && (
              <BarraBusqueda
                texto={busq.texto}
                total={busq.resultados.length}
                actual={busq.actual}
                buscando={busq.buscando}
                buscado={busq.buscado !== null && busq.buscado === busq.texto.trim()}
                onTexto={(texto) => setBusq((b) => ({ ...b, texto }))}
                onBuscar={(atras) => buscarEn(activa, atras)}
                onCerrar={() => {
                  busquedaSeq.current++;
                  setBusq(vacia);
                }}
              />
            )}
            <Visor
              capa={(n) =>
                (busq.abierta ? busq.resultados : []).map((r, i) =>
                  r.page !== n ? null : (
                    <div
                      key={i}
                      className={"resaltado" + (i === busq.actual ? " resaltado-actual" : "")}
                      style={{
                        left: r.rect.x0 * activa.zoom,
                        top: r.rect.y0 * activa.zoom,
                        width: (r.rect.x1 - r.rect.x0) * activa.zoom,
                        height: (r.rect.y1 - r.rect.y0) * activa.zoom,
                      }}
                    />
                  ),
                )
              }
              key={activa.clave}
              id={activa.id}
              paginas={activa.info.pages}
              zoom={activa.zoom}
              salto={{ pagina: activa.pagina, seq: activa.salto }}
              onAncho={(a) => (anchoVisor.current = a)}
              onPaginaVisible={(n) => n !== activa.pagina && despachar({ tipo: "irAPagina", clave: activa.clave, pagina: n })}
            />
            </div>
          </>
        )}
        {activa?.estado === "lista" && activa.id != null && panelDigital && (
          <PanelFirmasDigitales
            estados={verificaciones[activa.id] ?? null}
            onCerrar={() => setPanelDigital(false)}
            onIrAPagina={(n) => irA(activa.clave, n)}
          />
        )}
      </main>
      {firmandoDigital && (() => {
        const p = estado.pestanas.find((x) => x.clave === firmandoDigital);
        if (!p || p.id == null || !p.info) return null;
        const cols = p.firmar?.colocadas ?? [];
        const c = cols.find((x) => x.clave === p.firmar?.seleccion) ?? (cols.length === 1 ? cols[0] : null);
        const colocada: ColocadaDigital | null = c ? { pagina: c.pagina, caja: c.caja, firma: c.firma, tam: p.info.pages[c.pagina] } : null;
        return (
          <DialogoFirmaDigital
            key={firmandoDigital}
            colocada={colocada}
            variasColocadas={cols.length > 1}
            campo={c ? campoDeColocada(c, detectados.todos(lugares[p.id] ?? detectados.nuevos(0))) : null}
            onCancelar={() => setFirmandoDigital(null)}
            onFirmar={(origen, ap, campo) => firmarDigitalmente(p.clave, origen, ap, campo, c?.clave ?? null)}
          />
        );
      })()}
      {acercaDe && (
        <AcercaDe
          onCerrar={() => setAcercaDe(false)}
          automatica={actualizar.automatica}
          onAutomatica={actualizar.setAutomatica}
          onBuscar={actualizar.buscarAMano}
          buscando={actualizar.buscando}
        />
      )}
      {separando && estado.pestanas.find((p) => p.clave === separando)?.organizar && (
        <DialogoSeparar
          total={estado.pestanas.find((p) => p.clave === separando)!.organizar!.paginas.length}
          onCancelar={() => setSeparando(null)}
          onSeparar={(g) => separarEn(separando, g)}
        />
      )}
      {pideClave && (
        <DialogoContrasena
          key={pideClave.id}
          nombre={pideClave.nombre}
          onProbar={async (c) => {
            const ok = await api.desbloquear(pideClave.id, c).catch(() => false);
            if (ok) pideClave.resolver(c);
            return ok;
          }}
          onCancelar={() => pideClave.resolver(null)}
        />
      )}
      {dibujando && (
        <DialogoDibujar
          onCancelar={() => {
            lugarPendiente.current = null;
            setDibujando(false);
          }}
          onGuardar={async (nombre, png) => {
            try {
              firmaNueva(await api.firmasGuardarDibujo(nombre, png));
              setDibujando(false);
            } catch (e) {
              throw t("firmar.errorBiblioteca", { motivo: api.mensajeError(api.comoError(e), t) });
            }
          }}
        />
      )}
      {poniendoIniciales && activa?.modo === "firmar" && activa.info && (
        <DialogoIniciales
          biblioteca={biblioteca}
          elegida={firmaElegida?.id ?? null}
          total={activa.info.page_count}
          onCancelar={() => setPoniendoIniciales(false)}
          onColocar={({ firma, paginas, esquina, ancho }) => {
            const proporcion = firma.ancho / Math.max(1, firma.alto);
            const cajas = cajasIniciales(activa.info!.pages, paginas, proporcion, ancho, esquina);
            firmasDe(activa.clave, (x) =>
              firmas.agregarVarias(
                x,
                cajas.map(({ pagina, caja }) => ({ clave: nuevaColocada(), firma: firma.id, pagina, caja, fecha: false, rotacion: 0 })),
              ),
            );
            setPoniendoIniciales(false);
          }}
        />
      )}
      {importando && (
        <DialogoImportar
          ruta={importando}
          onCancelar={() => {
            lugarPendiente.current = null;
            setImportando(null);
          }}
          onGuardar={async (nombre, quitarFondo) => {
            try {
              firmaNueva(await api.firmasImportar(importando, nombre, quitarFondo));
              setImportando(null);
            } catch (e) {
              const err = api.comoError(e);
              throw err.tipo === "Corrupt" || err.tipo === "NotFound" ? t("firmar.errorImagen") : t("firmar.errorBiblioteca", { motivo: api.mensajeError(err, t) });
            }
          }}
        />
      )}
      {convertir.dialogos}
      {actualizar.vista && (
        <DialogoActualizacion
          vista={actualizar.vista}
          onInstalar={actualizar.instalar}
          onMasTarde={actualizar.masTarde}
          onCerrarMensaje={actualizar.cerrarMensaje}
        />
      )}
      {confirmacion && (
        <DialogoConfirmar
          {...confirmacion}
          onResponder={(si) => {
            confirmacion.resolver(si);
            setConfirmacion(null);
          }}
        />
      )}
    </div>
  );
}
