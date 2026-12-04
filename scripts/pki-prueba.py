#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
"""Servidor HTTP local para las pruebas de firma digital (solo 127.0.0.1, nunca en la app).

Uso: pki-prueba.py <carpeta-pki> <puerto> <openssl> [pid-padre]

- POST /tsa   → respuesta RFC 3161 hecha con `openssl ts -reply` (TSA de prueba).
- POST /ocsp  → respuesta OCSP de la CA intermedia con `openssl ocsp` (firmada por el respondedor de prueba).
- GET  /x.crl → archivos .crl de la carpeta.
- GET  /fallar o POST /basura → errores a propósito.

Termina solo cuando muere el proceso padre (la prueba que lo lanzó).
"""
import http.server
import os
import subprocess
import sys
import tempfile
import threading
import time

DIR, PUERTO, OPENSSL = sys.argv[1], int(sys.argv[2]), sys.argv[3]
PADRE = int(sys.argv[4]) if len(sys.argv) > 4 else None
# `openssl ts` y `openssl ca` usan archivos de número de serie: un pedido a la vez.
CANDADO = threading.Lock()


def correr(args, entrada):
    with CANDADO, tempfile.TemporaryDirectory() as t:
        q = os.path.join(t, "q.der")
        r = os.path.join(t, "r.der")
        with open(q, "wb") as f:
            f.write(entrada)
        subprocess.run([a.replace("{q}", q).replace("{r}", r) for a in args], check=True, cwd=DIR,
                       stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        with open(r, "rb") as f:
            return f.read()


class Manejador(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def responder(self, codigo, tipo, cuerpo):
        self.send_response(codigo)
        self.send_header("Content-Type", tipo)
        self.send_header("Content-Length", str(len(cuerpo)))
        self.end_headers()
        self.wfile.write(cuerpo)

    def do_POST(self):
        largo = int(self.headers.get("Content-Length", "0"))
        cuerpo = self.rfile.read(largo)
        try:
            if self.path == "/tsa":
                r = correr([OPENSSL, "ts", "-reply", "-config", "tsa.cnf", "-queryfile", "{q}", "-out", "{r}"], cuerpo)
                self.responder(200, "application/timestamp-reply", r)
            elif self.path == "/ocsp":
                time.sleep(float(os.environ.get("NCS_OCSP_DEMORA", "0")))
                r = correr([OPENSSL, "ocsp", "-index", "inter-index.txt", "-CA", "inter.crt", "-rsigner", "ocsp.crt",
                            "-rkey", "ocsp.key", "-reqin", "{q}", "-respout", "{r}", "-ndays", "7"], cuerpo)
                self.responder(200, "application/ocsp-response", r)
            elif self.path == "/basura":
                self.responder(200, "application/timestamp-reply", b"esto no es DER")
            else:
                self.responder(404, "text/plain", b"no")
        except Exception as e:  # noqa: BLE001
            self.responder(500, "text/plain", str(e).encode())

    def do_GET(self):
        nombre = self.path.lstrip("/")
        ruta = os.path.join(DIR, nombre)
        if nombre.endswith(".crl") and "/" not in nombre and os.path.exists(ruta):
            with open(ruta, "rb") as f:
                self.responder(200, "application/pkix-crl", f.read())
        else:
            self.responder(404, "text/plain", b"no")


def vigilar_padre():
    while True:
        time.sleep(1)
        if PADRE is not None:
            try:
                os.kill(PADRE, 0)
            except OSError:
                os._exit(0)


threading.Thread(target=vigilar_padre, daemon=True).start()
servidor = http.server.ThreadingHTTPServer(("127.0.0.1", PUERTO), Manejador)
print("listo", flush=True)
servidor.serve_forever()
