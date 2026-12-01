# Etapa 1 — Verificación

Mac: Apple Silicon, macOS 27.2. Versión 0.1.0. Fecha: 2026-12-01.

## Automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias Rust (`cargo deny`) y npm | OK |
| Pruebas Rust (motor + app) | OK |
| Pruebas de interfaz (vitest) | OK |
| `.app` y `.dmg` (6,9 MB) firmados ad hoc, `codesign --verify --deep --strict` | OK |
| PDF de 500 páginas: abrir + primera página (release) | 20 ms |

## Manual hecha por el agente (capturas de la ventana)

| Punto | Resultado |
|---|---|
| Abrir un PDF desde el sistema (`open -a "NCS PDF" archivo.pdf`, igual que el Finder) | OK |
| Manual de Studio (114 págs.): visor, miniaturas, zoom, indicador de página | OK |
| Archivo dañado (`roto.pdf`) junto a uno sano: error solo en su pestaña | OK |
| Conexiones de red de la app abierta (`lsof -i`) | 0 |

## Pendiente de probar a mano (requiere clics o teclado en la ventana)

- [ ] Instalar desde el `.dmg` (clic derecho → Abrir la primera vez: firma ad hoc sin notarizar).
- [ ] Doble clic en un PDF del Finder con «Abrir con → NCS PDF».
- [ ] Arrastrar uno o varios PDF a la ventana.
- [ ] PDF con contraseña: una mala (vuelve a pedir) y la buena (abre).
- [ ] ⌘F: buscar «contraseña» y una palabra en MAYÚSCULAS; ↩ / ⇧↩ recorren y resaltan.
- [ ] Índice: en un PDF con marcadores aparece la pestaña «Índice» del panel lateral y salta a la página.
- [ ] ⌘P: diálogo de impresión de macOS con vista previa; también en un PDF con contraseña.
- [ ] Mover o borrar el archivo con la pestaña abierta: las páginas siguen viéndose.
- [ ] Menú NCS PDF → Acerca de: versión, licencia, «Código fuente», «Componentes de terceros».
- [ ] Idioma del sistema en inglés → interfaz y menú en inglés.
