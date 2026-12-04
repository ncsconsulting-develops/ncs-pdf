# Etapa 4 — Verificación (firma digital con certificado y verificación)

Mac Apple Silicon con macOS 27.2. Versión 0.1.0 (sin cambio de número). Fecha: 2026-12-04.

## Verificación automática (`bash scripts/empaquetar.sh`)

| Punto | Resultado |
|---|---|
| Licencias de Rust (`cargo deny check licenses`) y de npm | OK. Dependencias nuevas, todas MIT/Apache-2.0/ISC: `cms`, `x509-cert`, `der`, `spki`, `x509-tsp`, `x509-ocsp`, `rsa`, `p256`, `p384`, `ecdsa`, `sha2`, `sha1`, `p12-keystore`, `cryptoki`, `security-framework`, `ureq` (TLS del sistema, sin `ring` ni OpenSSL), `zeroize`. `THIRD-PARTY-NOTICES.md` regenerado (575 de Rust, 6 de npm). OpenSSL figura en los avisos solo porque `native-tls` lo usa en Linux: en Mac no se compila ni se enlaza (`otool -L`: solo bibliotecas del sistema) |
| `cargo deny check advisories` | OK. `lru` subió a 0.19 (dos avisos de la etapa 1). Los avisos de `rsa` (Marvin) y `elliptic-curve` (tiempos) quedan ignorados con su motivo en `deny.toml`: la firma es local, sin un servicio que alguien pueda medir |
| Pruebas de Rust (motor, firma y app) | 185 OK (y 6 ignoradas a propósito: rendimiento, muestras y la PKI para revisar a mano). Nuevas: motor `firma_digital` (14), crate `ncs-pdf-firma`: unitarias (9), `.p12` (7), CMS (3), sello de tiempo y revocación (7), PAdES de punta a punta (16), Llavero (2), token PKCS#11 (3); app (6) |
| Pruebas de interfaz (vitest) | 122 OK. Nuevas: `firmar/digital` (7), cinta (Firmar con certificado y Firmas digitales), menú, inicio |
| `.app` y `.dmg` (8,4 MB) con firma ad hoc; `codesign --verify --deep --strict` | OK |

### Cómo se prueba la firma sin tocar nada real

- **PKI de prueba desechable**, hecha con `openssl` al correr las pruebas: raíz RSA 3072 → intermedia RSA 2048 → hojas
  RSA 2048 (con RUT en `serialNumber`), RSA 3072 y ECDSA P-256, una hoja revocada, TSA y respondedor OCSP. Ninguna clave
  queda en el repositorio.
- **Servidor local** (`scripts/pki-prueba.py`, solo 127.0.0.1): sellos de tiempo con `openssl ts`, OCSP con
  `openssl ocsp` y las CRL. Muere con la prueba que lo lanzó.
- Cada PDF firmado se guarda en `~/ncs-build/ncs-pdf/muestras-etapa4/` y se pasa por **pdfsig** (poppler), **qpdf
  --check** y **pyHanko 0.38** (`pyhanko sign validate --trust raíz-de-prueba`, venv en `~/ncs-build/ncs-pdf/venv-pruebas`).
  La prueba falla si alguno reprueba.

### Resultados de los validadores independientes

| Muestra | Nivel | pdfsig | pyHanko | qpdf |
|---|---|---|---|---|
| `b-b-rsa2048`, `b-b-rsa3072` | B-B | Signature is Valid · ETSI.CAdES.detached · Total document signed | INTACT, trusted, «judged VALID» | OK |
| `b-b-ecdsa` (P-256) | B-B | Valid | VALID | OK |
| `b-t` (TSA local) | B-T | Valid | VALID · «The timestamp token is cryptographically sound… TSA certificate is trusted» | OK |
| `b-lt` (TSA + OCSP/CRL en `/DSS`) | B-LT | Valid | VALID · «All modifications relate to signature maintenance» | OK |
| `dos-firmas` (RSA y luego ECDSA, una sobre otra) | B-B ×2 | 2 × Valid | 2 × VALID · la primera: «modifications relate to signing and form filling» | OK |
| `xref-en-flujo` (PDF con flujos de objetos, hecho con qpdf) | B-B | Valid | VALID | OK |
| `cifrado` (AES-256 con contraseña) | B-B | Valid | VALID | OK |
| `visible` (en un campo de firma existente, con texto) | B-B | Valid | VALID | OK |

pdfsig dice además «Certificate issuer isn't Trusted»: es lo esperable (la raíz de prueba no está en su base NSS).

**B-LT, comprobado sin red**: `scripts/validar-dss.py` valida con pyhanko-certvalidator el firmante y la TSA usando
solo lo que trae el `/DSS` (sin buscar nada, revocación obligatoria): «válido sin red» para los dos (5 certificados,
2 OCSP, 1 CRL). `pyhanko sign adesverify` (validación AdES completa) pide además un sello de tiempo del documento
posterior (B-LTA) para usar la información de revocación en el pasado: rechaza igual una firma B-LT hecha por el propio
pyHanko con `--with-validation-info` (lo probé con la misma PKI). B-LTA quedó anotado en `docs/ideas-1.1.md`.

## Verificación hecha por el agente

| Punto | Resultado |
|---|---|
| **Llavero de macOS**, con un llavero temporal creado por la prueba (`security create-keychain` en una carpeta temporal, importa el `.p12` de prueba con `-A`, `set-key-partition-list`, firma RSA y ECDSA, verifica con `openssl cms -verify`, borra el llavero) | OK, sin diálogos. La lista de búsqueda de llaveros del usuario queda igual (la prueba la compara y la restaura) |
| **Token PKCS#11 con SoftHSM2** (`brew install softhsm`): token en una carpeta temporal, claves RSA y ECDSA importadas, certificados creados con cryptoki; listar tokens sin PIN, certificados con PIN, firmar, PIN erróneo | OK |
| Firmas que no deben pasar: un byte del documento cambiado («Alterada»), hueco del `/ByteRange` con bytes ajenos (firma envuelta), bytes agregados sin `%%EOF`, OCSP o CRL con la firma rota (se descartan), certificado revocado (no se firma), TSA caída o que responde basura (queda B-B con aviso), LTV sin respuesta (queda B-T con aviso), sin TSA ni LTV (una `Red` que hace fallar la prueba si se usa) | OK |
| App de desarrollo con un PDF con dos firmas: aviso «Este documento tiene 2 firma(s) digital(es)», panel de firmas y diálogo de firma | OK, con capturas de la ventana (en `~/ncs-build/ncs-pdf/muestras-etapa4/captura-*.png`) |
| App empaquetada instalada en `/Applications` (con `ditto`) y abierta con `open -a` y la muestra B-LT | OK: firma ad hoc válida, aviso de documento firmado. **Conexiones de red (`lsof -i`): 0** (sin TSA configurada) |

Para las capturas del panel y del diálogo hice cambios temporales en `App.tsx` (abrirlos al iniciar), ya revertidos. La
carpeta `~/Library/Application Support/NCS PDF/` no quedó creada.

## Falta probar a mano

- [ ] **Adobe Acrobat Reader con el certificado real de Nico** (la prueba de verdad, §4 y §8 del diseño): firmar un
  contrato con «Firmar con certificado» (invisible y visible), abrirlo en Acrobat Reader: no debe decir que el documento
  cambió ni que la firma es inválida. El visto verde depende de que el emisor esté en la AATL de Adobe.
- [ ] Lo mismo con **sello de tiempo** (URL de la TSA de su proveedor en «Ajustes de la firma digital») y con **LTV**:
  Acrobat no debería mostrar «LTV no habilitado» si los servidores del certificado respondieron.
- [ ] **Dos personas firmando en orden**: abrir en Acrobat; las dos firmas válidas.
- [ ] **Certificado real en el Llavero** (no el temporal de las pruebas): aparece en la lista; al firmar, macOS pide
  permiso (Permitir / Permitir siempre / Denegar; «Denegar» debe dar «Se canceló el permiso…»).
- [ ] **Token USB real** con la biblioteca del fabricante (SafeNet, ePass, Bit4id…): la biblioteca se encuentra sola o
  con «Elegir biblioteca…»; «Buscar tokens conectados» no pide PIN; PIN erróneo avisa sin bloquear; firma.
- [ ] Un `.p12`/`.pfx` real exportado desde Windows (cifrado clásico) y uno de OpenSSL 3 (AES): contraseña errónea avisa.
- [ ] Panel de firmas con un PDF firmado por otra persona en Adobe o en otro programa (firmas `adbe.pkcs7.detached`).
- [ ] PDF certificado con «solo llenar formularios y firmar» (DocMDP P=2): sin campo, avisa; firmando en su campo, Acrobat
  conserva la certificación.
- [ ] Verificar con la red del Mac apagada que firmar sin TSA funciona igual y que `lsof -i` sigue en 0.
- [ ] También quedan pendientes los puntos manuales de las etapas 1, 2 y 3.

## Decisiones tomadas durante la construcción

- **Arquitectura**: el motor (MuPDF) arma la actualización incremental con marcadores (`/ByteRange [0 9999999999 …]` y
  `/Contents <00…>`) y después escribe el `/ByteRange` real en el mismo ancho; la criptografía vive en un crate aparte,
  `ncs-pdf-firma`, puro Rust. MuPDF ya deja sin cifrar el `/Contents` del diccionario de firma en PDF cifrados (lo
  comprobé antes de decidir).
- **Sin red por defecto**: la TSA está vacía y LTV apagado; toda conexión pasa por el trait `Red` y, sin ajustes, se usa
  `SinRed`, que no puede conectarse. El diálogo dice qué servidor se contactará antes de firmar.
- **B-LT solo con sello de tiempo** (así lo define PAdES). Con LTV y sin TSA se agrega el `/DSS` pero el nivel queda B-B,
  con aviso.
- **Si la TSA falla, la firma se hace igual (B-B) con un aviso**, en vez de no firmar. Si la revocación dice que el
  certificado del firmante está **revocado, no se firma**.
- **`/M` en UTC** (`D:…Z`): Rust no trae la zona horaria local sin otra dependencia; el texto visible sí usa la hora
  local con su zona.
- **Apariencia visible**: usa la firma colocada en la página (la seleccionada, o la única), con una banda de dos líneas
  debajo («Firmado digitalmente por …» y la fecha); o solo el texto. Si la firma colocada cae sobre un campo de firma
  vacío del PDF, se firma en ese campo. Las otras firmas colocadas no se guardan con la firma digital (se avisa).
- **DocMDP**: P=1 no se firma; **P=2 solo en un campo de firma existente** (corrección de la revisión: agregar un campo
  nuevo rompería la certificación en Acrobat); P=3 sin restricción.
- **PKCS#11**: la biblioteca se carga una vez por proceso y no se finaliza (SoftHSM y varias bibliotecas de tokens fallan
  al reiniciarse); el PIN se prueba solo en el token elegido.
- **Llavero**: `security-framework` con la función `macos-12` (la app ya pide macOS 12). La cadena se completa con lo que
  conoce el sistema y con los certificados del llavero.
- **Verificación**: integridad con los bytes originales de los atributos firmados; `signing-certificate-v2` y
  `content-type` comprobados; la hora del sello solo se usa si la TSA es de confianza; «cambios después» distingue más
  firmas, datos de validación (`/DSS` sin tocar nada más) y otros cambios. La confianza usa `SecTrust` sin red.
- **TDD**: en el motor (Task 1) y en la revisión, las pruebas se escribieron primero y fallaron (no compilaban). En el
  crate de firma y la interfaz escribí prueba y código en el mismo paso en varios casos.

## Revisión final (revisor independiente, modelo Opus)

Resultado: 1 crítico, 8 importantes y 9 menores. Corregidos:

1. **Crítico — firma envuelta**: el CMS se tomaba de lo que hubiera entre los tramos del `/ByteRange`. Ahora el hueco
   tiene que ser exactamente `<hex>` e igual a `/Contents` del diccionario (`contenido_envuelto_no_se_acepta`).
2. Atributos firmados recodificados (rompía firmas válidas de otros programas): se usan los bytes originales.
3. Firma ilegible mostrada como «el documento cambió»: ahora es su propio estado («No se pudo comprobar»).
4. Actualizaciones posteriores con «/DSS» contadas como solo validación aunque cambiaran otra cosa; bytes sin `%%EOF` no
   contados (`solo_validacion_detecta_cambios`, `bytes_agregados_sin_eof_son_un_cambio`).
5. Sello de tiempo aceptado sin mirar quién lo emite: la TSA tiene que ser de confianza y de sellado de tiempo.
6. PIN probado en todos los tokens: ahora solo en el elegido; listar tokens no pide PIN.
7. Campos anidados (`form1[0].Firma1[0]`): los lugares dan el nombre completo (`campo_anidado_por_nombre_completo`).
8. DocMDP P=2 con campo nuevo (`certificado_p2_solo_en_campo_existente`).
9. OCSP y CRL sin comprobar su firma ni vigencia (`ocsp_o_crl_alterados_no_se_aceptan`).
10–18 (menores): certificado revocado no se firma (`certificado_revocado_no_se_firma`), `/SigFlags 3` también en campo
   existente, error de verificación visible, reserva mayor con TSA, CKA_ID vacío, `signing-certificate-v2` y
   `content-type` comprobados, avisos de `cargo deny`, clave única en el panel.

**Menores que quedan pendientes:**
- La contraseña y el PIN viajan como texto de JavaScript (no se pueden borrar de la memoria del WebView; se descartan al
  cerrar el diálogo) y `p12-keystore` no borra sus copias internas de la clave descifrada.
- `/NeedAppearances true` de un formulario existente no se toca (Acrobat podría ofrecer guardar cambios al abrir).
- Un `%%EOF` dentro de un flujo binario de una actualización posterior puede partirla en dos al contar cambios.
- Los mensajes de `SecTrust` («certificate is not trusted») llegan en el idioma del sistema, no traducidos.
- Un certificado vencido solo se avisa en el diálogo (no impide firmar).
- Si la firma no cabe en lo reservado, el reintento vuelve a pedir el permiso del Llavero o el PIN (raro: la reserva es
  amplia).

## Lo que no hace esta etapa

- Firma de certificación (DocMDP), B-LTA, motivo y lugar de la firma, servicios de firma en línea (queda el punto de
  conexión: otro `impl Firmante`), Windows (queda el módulo de plataforma). Anotado en `docs/ideas-1.1.md`.
