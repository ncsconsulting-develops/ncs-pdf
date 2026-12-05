// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 NCS Developer

// Puente con el motor (Rust). Los tipos son espejo de ncs-pdf-core.
import { Channel, invoke } from "@tauri-apps/api/core";

export type DocId = number;
export interface OpenOutcome { id: DocId; locked: boolean }
/** `rotacion`: /Rotate original de la página (0, 90, 180 o 270); `width`/`height` ya rotados. */
export interface PageSize { width: number; height: number; rotacion: number }
/**
 * `permite_editar` / `permite_anotar` / `permite_imprimir`: restricciones del autor (permisos del PDF). `docmdp`: certificación
 * (`P` = 1 sin cambios, 2 formularios y firmas, 3 también anotaciones), o null.
 */
export interface DocInfo {
  page_count: number; pages: PageSize[]; title: string | null; path: string; firmado: boolean; anotaciones: boolean; cifrado: boolean;
  firmas_digitales: boolean; permite_editar: boolean; permite_anotar: boolean; permite_imprimir: boolean; docmdp: number | null;
}
/** Una página de una receta. `rotacion`: la agregada por el usuario (múltiplo de 90). */
export interface PaginaRef { doc: DocId; page: number; rotacion: number }
export interface RectPt { x0: number; y0: number; x1: number; y1: number }
export interface SearchHit { page: number; rects: RectPt[] }
export interface OutlineItem { title: string; page: number | null; children: OutlineItem[] }
export type TipoError = "NotFound" | "NotAPdf" | "Corrupt" | "Locked" | "NoSuchDoc" | "PageOutOfRange" | "SinPaginas" | "Escritura" | "Certificado" | "CertificadoSoloCampos" | "ReservaChica" | "CampoFirma" | "ImagenGrande" | "Firmado" | "Restringido" | "BloqueCambio" | "Cancelado" | "FormatoNoAdmitido" | "Internal";
export interface EngineError { tipo: TipoError; detalle?: unknown }

export const abrirDocumento = (ruta: string) => invoke<OpenOutcome>("abrir_documento", { ruta });
export const desbloquear = (id: DocId, contrasena: string) => invoke<boolean>("desbloquear", { id, contrasena });
export const infoDocumento = (id: DocId) => invoke<DocInfo>("info_documento", { id });
export const buscar = (id: DocId, texto: string) => invoke<SearchHit[]>("buscar", { id, texto });
export const indice = (id: DocId) => invoke<OutlineItem[]>("indice", { id });
export const cerrarDocumento = (id: DocId) => invoke<void>("cerrar_documento", { id });
/** Falla con un código (`CODIGOS_IMPRIMIR`); ver `mensajeImpresion`. */
export const imprimir = (id: DocId, contrasena: string | null) => invoke<void>("imprimir", { id, contrasena });
const CODIGOS_IMPRIMIR = ["Ilegible", "Contrasena", "Restringido", "Ocupado", "NoDisponible", "Documento"];
/** Texto de un error al imprimir: el código se traduce; cualquier otra cosa va como detalle técnico. */
export function mensajeImpresion(e: unknown, t: (clave: string) => string): string {
  if (typeof e === "string" && CODIGOS_IMPRIMIR.includes(e)) return t(`imprimir.errores.${e}`);
  const base = t("imprimir.errores.Interno");
  return e == null || String(e) === "" ? base : `${base} (${String(e)})`;
}
/** Copia byte a byte del archivo abierto (conserva anotaciones, formularios, firmas y contraseña). */
export const guardarCopia = (id: DocId, destino: string) => invoke<void>("guardar_copia", { id, destino });
export const componer = (paginas: PaginaRef[], destino: string) => invoke<void>("componer", { paginas, destino });
/** Partes escritas en orden; si una falló, `error` (las anteriores quedan guardadas). */
export interface Separado { rutas: string[]; error: EngineError | null }
export const separar = (grupos: PaginaRef[][], carpeta: string, base: string) =>
  invoke<Separado>("separar", { grupos, carpeta, base });
/** Avisa al proceso si hay cambios sin guardar (para frenar la salida desde el Dock). */
export const marcarCambios = (hay: boolean) => invoke<void>("marcar_cambios", { hay });
export const existe = (ruta: string) => invoke<boolean>("existe", { ruta });
export const archivosPendientes = () => invoke<string[]>("archivos_pendientes");

/** Lugar donde parece que va una firma. `rect` en puntos de la página tal como se ve (como la búsqueda). */
export interface LugarFirma { pagina: number; rect: RectPt; tipo: "campo" | "texto" | "linea"; etiqueta: string; campo?: string | null }
export interface FirmaGuardada { id: string; nombre: string; tipo: "dibujada" | "imagen"; ancho: number; alto: number }
/** Una firma colocada: qué firma de la biblioteca, en qué página y dónde (puntos de vista). */
export interface EstampaUi { pagina: number; rect: RectPt; firma: string }
/** Una línea de texto (la fecha): `x, y` = comienzo de la línea base, en puntos de vista. */
export interface TextoFecha { pagina: number; x: number; y: number; tamano: number; texto: string }
export type ModoFirma = "contenido" | "incremental";

/** Lugares de firma de las páginas `[desde, hasta)` (base 0). */
export const lugaresFirma = (id: DocId, desde: number, hasta: number) => invoke<LugarFirma[]>("lugares_firma", { id, desde, hasta });
export const firmasListar = () => invoke<FirmaGuardada[]>("firmas_listar");
export const firmasGuardarDibujo = (nombre: string, png: Uint8Array) =>
  invoke<FirmaGuardada>("firmas_guardar_dibujo", { nombre, png: Array.from(png) });
export const firmasImportar = (ruta: string, nombre: string, quitarFondo: boolean) =>
  invoke<FirmaGuardada>("firmas_importar", { ruta, nombre, quitarFondo });
export const firmasRenombrar = (id: string, nombre: string) => invoke<FirmaGuardada>("firmas_renombrar", { id, nombre });
export const firmasBorrar = (id: string) => invoke<void>("firmas_borrar", { id });
export const firmar = (id: DocId, estampas: EstampaUi[], textos: TextoFecha[], destino: string) =>
  invoke<ModoFirma>("firmar", { id, estampas, textos, destino });

// ── Escribir y editar (etapa 5) ─────────────────────────────────────────────────────────────────────────────

export type Rgb = [number, number, number];
/** Letra para escribir. `original`: la del bloque que se edita (si sirve; si no, la más parecida). */
export type Familia = "original" | "helvetica" | "times" | "courier" | "notosans" | "notoserif";
export type Alineacion = "izquierda" | "centro" | "derecha" | "justificada";
/** `tamano` y `interlineado` (distancia entre líneas base; 1,2 × tamaño si falta) en puntos. */
export interface EstiloTexto {
  familia: Familia; negrita: boolean; cursiva: boolean; tamano: number; color: Rgb; alineacion: Alineacion; interlineado?: number | null;
}
export interface LineaTexto { rect: RectPt; base: number; texto: string }
/** Un párrafo de una página (coordenadas de vista). `disponibles`: lo que la letra original puede escribir (null: no sirve). */
export interface BloqueTexto {
  pagina: number; indice: number; rect: RectPt; lineas: LineaTexto[]; texto: string; fuente: string; familia: Familia;
  negrita: boolean; cursiva: boolean; tamano: number; color: Rgb; interlineado: number; alineacion: Alineacion;
  disponibles: string | null; fondo: Rgb;
}
/** Cuadro nuevo: se usan el ancho y el borde de arriba de `rect` (primera línea base a 0,8 × tamaño). */
export interface TextoNuevo { pagina: number; rect: RectPt; texto: string; estilo: EstiloTexto }
/** Un bloque existente con su texto nuevo; `rect` es el del bloque al leerlo. */
export interface BloqueEditado { pagina: number; indice: number; rect: RectPt; texto: string; estilo: EstiloTexto }
/** Rectángulo que tapa; con `borrar`, lo de abajo se quita del archivo. */
export interface Tapa { pagina: number; rect: RectPt; color: Rgb; borrar: boolean }
/** `[x0,y0, x1,y1, x2,y2, x3,y3]`: arriba izq., arriba der., abajo izq., abajo der. (vista). */
export type Quad = [number, number, number, number, number, number, number, number];
export type Punto = [number, number];
/** Marca: anotación estándar. Nota: ícono de 20 × 20 pt con su esquina de arriba a la izquierda en (`x`, `y`). */
export type Marca =
  | { tipo: "resaltado" | "subrayado" | "tachado"; pagina: number; quads: Quad[]; color: Rgb; opacidad: number }
  | { tipo: "rectangulo"; pagina: number; rect: RectPt; color: Rgb; grosor: number; opacidad: number }
  | { tipo: "linea"; pagina: number; a: Punto; b: Punto; flecha: boolean; color: Rgb; grosor: number; opacidad: number }
  | { tipo: "trazo"; pagina: number; trazos: Punto[][]; color: Rgb; grosor: number; opacidad: number }
  | { tipo: "nota"; pagina: number; x: number; y: number; texto: string; color: Rgb };
export interface Ediciones { textos: TextoNuevo[]; bloques: BloqueEditado[]; tapas: Tapa[]; marcas: Marca[] }
/** `sustituidas`: bloques escritos con una letra parecida; `sin_letra`: algún carácter salió «?». */
export interface ResultadoEdicion { modo: ModoFirma; sustituidas: number; sin_letra: boolean }

export const bloquesTexto = (id: DocId, pagina: number) => invoke<BloqueTexto[]>("bloques_texto", { id, pagina });
export const colorFondo = (id: DocId, pagina: number, rect: RectPt) => invoke<Rgb>("color_fondo", { id, pagina, rect });
export const seleccionTexto = (id: DocId, pagina: number, a: Punto, b: Punto) => invoke<Quad[]>("seleccion_texto", { id, pagina, a, b });
export const editar = (id: DocId, ediciones: Ediciones, destino: string) => invoke<ResultadoEdicion>("editar", { id, ediciones, destino });

// ── Convertir (etapa 6) ─────────────────────────────────────────────────────────────────────────────────

/** Avance: páginas (o archivos) de una conversión; bytes de la descarga de LibreOffice. */
export interface AvanceConversion { hecho: number; total: number }
export type TipoErrorConversion =
  | "Cancelado" | "Ocupado" | "SinLibreOffice" | "LibreOffice" | "TiempoAgotado" | "NoDisponible" | "Descarga" | "Verificacion" | "Motor";
/** `detalle`: texto en LibreOffice, Descarga y Verificacion; un `EngineError` en Motor. */
export interface ErrorConversion { tipo: TipoErrorConversion; detalle?: unknown }
/** `paginas` base 0 (vacío = todas). Los archivos se llaman `<base>-<n>.<formato>`. */
export interface OpcionesImagenes { formato: "png" | "jpg"; ppp: number; paginas: number[]; carpeta: string; base: string }
export interface EstadoLibreOffice { disponible: boolean; origen: "aplicaciones" | "descargado" | null; puedeDescargar: boolean; tamanoMb: number }

const canal = (alAvanzar: (a: AvanceConversion) => void) => new Channel<AvanceConversion>(alAvanzar);
export const convertirAWord = (id: DocId, destino: string, alAvanzar: (a: AvanceConversion) => void) =>
  invoke<void>("convertir_a_word", { id, destino, avance: canal(alAvanzar) });
/** Devuelve cuántos caracteres (sin contar espacios) tiene el texto: 0 = el PDF no tiene texto (¿un escaneo?). */
export const convertirATexto = (id: DocId, destino: string, alAvanzar: (a: AvanceConversion) => void) =>
  invoke<number>("convertir_a_texto", { id, destino, avance: canal(alAvanzar) });
/** Devuelve las rutas escritas. Reemplaza las que ya existían: antes, `archivosExistentes`. */
export const convertirAImagenes = (id: DocId, opciones: OpcionesImagenes, alAvanzar: (a: AvanceConversion) => void) =>
  invoke<string[]>("convertir_a_imagenes", { id, opciones, avance: canal(alAvanzar) });
export const archivosExistentes = (carpeta: string, nombres: string[]) => invoke<string[]>("archivos_existentes", { carpeta, nombres });
/** Varias imágenes o un documento de oficina (con LibreOffice). */
export const convertirAPdf = (rutas: string[], destino: string, alAvanzar: (a: AvanceConversion) => void) =>
  invoke<void>("convertir_a_pdf", { rutas, destino, avance: canal(alAvanzar) });
export const cancelarConversion = () => invoke<void>("cancelar_conversion");
export const estadoLibreOffice = () => invoke<EstadoLibreOffice>("estado_libreoffice");
/** El avance es en bytes; después del total se instala (sin avance y sin poder cancelar). */
export const descargarLibreOffice = (alAvanzar: (a: AvanceConversion) => void) => invoke<void>("descargar_libreoffice", { avance: canal(alAvanzar) });

/** Cancelar no es un error: no se avisa. */
export function esCancelado(e: unknown): boolean {
  if (!e || typeof e !== "object" || !("tipo" in e)) return false;
  const err = e as ErrorConversion;
  return err.tipo === "Cancelado" || (err.tipo === "Motor" && comoError(err.detalle).tipo === "Cancelado");
}

const LARGO_DETALLE = 200;

/** Texto de un error de conversión. Los del motor se traducen como siempre (salvo «Restringido»: no permite copiar). */
export function mensajeConversion(e: unknown, t: (clave: string) => string): string {
  if (!e || typeof e !== "object" || !("tipo" in e)) return mensajeError(comoError(e), t);
  const err = e as ErrorConversion;
  if (err.tipo === "Motor") {
    const motor = comoError(err.detalle);
    return motor.tipo === "Restringido" ? t("convertir.error.Restringido") : mensajeError(motor, t);
  }
  const base = t(`convertir.error.${err.tipo}`);
  if (typeof err.detalle !== "string" || !err.detalle.trim()) return base;
  const d = err.detalle.trim();
  return `${base} (${d.length > LARGO_DETALLE ? `${d.slice(0, LARGO_DETALLE)}…` : d})`;
}

// ── Firma digital (etapa 4) ─────────────────────────────────────────────────────────────────────────────

/** Ajustes de la firma digital. Sin TSA ni LTV, firmar no usa la red. */
export interface AjustesFirma { tsa: string; ltv: boolean; pkcs11: string }
export interface InfoCertificado {
  nombre: string; emisor: string; identificador: string | null; serie: string; desde: string; hasta: string; huella: string; uso_firma: boolean;
}
export interface IdentidadLlavero { huella: string; info: InfoCertificado }
export interface CertToken { ranura: number; token: string; id: string; info: InfoCertificado }
/** De dónde sale la clave. La contraseña y el PIN no se guardan. */
export type Origen =
  | { tipo: "p12"; ruta: string; contrasena: string }
  | { tipo: "llavero"; huella: string }
  | { tipo: "token"; modulo: string; ranura: number; id: string; pin: string };
/** Apariencia visible: una firma de la biblioteca (opcional) y líneas de texto, en `rect` (puntos de vista). */
export interface AparienciaUi { pagina: number; rect: RectPt; firma: string | null; lineas: string[] }
export type Nivel = "B-B" | "B-T" | "B-LT";
export type AvisoFirma =
  | { tipo: "TsaFallo"; detalle: string }
  | { tipo: "LtvSinSello" }
  | { tipo: "LtvIncompleto"; detalle: string[] }
  | { tipo: "Revocado"; detalle: string[] };
export interface ResultadoFirma { nivel: Nivel; avisos: AvisoFirma[]; firmante: InfoCertificado }
export type TipoErrorFirma =
  | "Contrasena" | "SinClave" | "Formato" | "Algoritmo" | "Cancelado" | "Pin" | "PinBloqueado" | "Dispositivo" | "Revocado" | "Red"
  | "SelloInvalido" | "Motor" | "Interno";
export interface ErrorFirma { tipo: TipoErrorFirma; detalle?: unknown }
export interface EstadoFirma {
  campo: string;
  firmante: InfoCertificado | null;
  nombre_declarado: string | null;
  hora_declarada: string | null;
  hora_sello: string | null;
  sello_valido: boolean | null;
  sello_confiable: boolean | null;
  integridad: "intacta" | "alterada" | "ilegible";
  cubre_todo: boolean;
  firmas_despues: number;
  validacion_despues: number;
  otros_cambios_despues: number;
  confianza: { estado: "confiable" } | { estado: "no_confiable"; detalle: string } | { estado: "no_comprobada" };
  nivel: string | null;
  sub_filter: string;
  pagina: number | null;
  visible: boolean;
  sello_documento: boolean;
}

export const firmaAjustes = () => invoke<AjustesFirma>("firma_ajustes");
export const firmaGuardarAjustes = (nuevos: AjustesFirma) => invoke<AjustesFirma>("firma_guardar_ajustes", { nuevos });
export const certificadoP12 = (ruta: string, contrasena: string) => invoke<InfoCertificado>("certificado_p12", { ruta, contrasena });
export const llaveroIdentidades = () => invoke<IdentidadLlavero[]>("llavero_identidades");
export const pkcs11Bibliotecas = () => invoke<string[]>("pkcs11_bibliotecas");
export interface TokenP11 { ranura: number; nombre: string }
export const pkcs11Tokens = (modulo: string) => invoke<TokenP11[]>("pkcs11_tokens", { modulo });
export const pkcs11Certificados = (modulo: string, ranura: number, pin: string) => invoke<CertToken[]>("pkcs11_certificados", { modulo, ranura, pin });
export const firmarDigital = (id: DocId, origen: Origen, campo: string | null, apariencia: AparienciaUi | null, destino: string) =>
  invoke<ResultadoFirma>("firmar_digital", { id, origen, campo, apariencia, destino });
export const verificarFirmas = (id: DocId) => invoke<EstadoFirma[]>("verificar_firmas", { id });

/** Texto de un error de la firma digital (los del motor se traducen como siempre). */
export function mensajeErrorFirma(e: unknown, t: (clave: string, v?: Record<string, string | number>) => string): string {
  const err = (e && typeof e === "object" && "tipo" in e ? e : { tipo: "Interno", detalle: String(e) }) as ErrorFirma;
  if (err.tipo === "Motor") return mensajeError(comoError(err.detalle), t);
  const base = t(`errorFirma.${err.tipo}`);
  if (err.tipo === "Revocado" && Array.isArray(err.detalle)) return t("errorFirma.Revocado", { nombres: err.detalle.join(", ") });
  const conDetalle = ["Formato", "Algoritmo", "Dispositivo", "Red", "SelloInvalido", "Interno"];
  return conDetalle.includes(err.tipo) && typeof err.detalle === "string" && err.detalle ? `${base} (${err.detalle})` : base;
}

const enWindows = typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent);

/** URL de la imagen de una página (base 0). `escala` = píxeles por punto PDF. */
export function urlPagina(id: DocId, pagina: number, escala: number): string {
  const base = enWindows ? "http://ncspdf.localhost" : "ncspdf://localhost";
  return `${base}/pagina/${id}/${pagina}?escala=${escala.toFixed(2)}`;
}

const baseProtocolo = () => (enWindows ? "http://ncspdf.localhost" : "ncspdf://localhost");
/** URL del PNG de una firma de la biblioteca. */
export const urlFirma = (id: string) => `${baseProtocolo()}/firma/${id}`;
/** URL de la vista previa de una imagen a importar (con o sin fondo blanco). */
export const urlVistaImagen = (ruta: string, quitarFondo: boolean) =>
  `${baseProtocolo()}/vista?ruta=${encodeURIComponent(ruta)}&fondo=${quitarFondo ? 1 : 0}`;

/** Texto para mostrar un error del motor. El de escritura suma el detalle del sistema (disco lleno, permisos…). */
export function mensajeError(e: EngineError, t: (clave: string) => string): string {
  const base = t(`errores.${e.tipo}`);
  return e.tipo === "Escritura" && typeof e.detalle === "string" && e.detalle ? `${base} (${e.detalle})` : base;
}

/** Los errores del motor llegan como { tipo, detalle }; cualquier otra cosa se trata como interna. */
export function comoError(e: unknown): EngineError {
  if (e && typeof e === "object" && "tipo" in e) return e as EngineError;
  return { tipo: "Internal", detalle: String(e) };
}
