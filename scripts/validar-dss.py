#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 NCS Developer
"""Comprueba que el /DSS de un PDF alcanza para validar sin red (PAdES B-LT), con pyhanko-certvalidator.

Uso: <python del venv de pyHanko> validar-dss.py <archivo.pdf> <raiz.crt>
Valida cada certificado de entidad final del /DSS (firmante y TSA) usando solo los certificados, OCSP y CRL que
trae el archivo (sin buscar nada en la red) y con la revocación obligatoria. Imprime «DSS OK» o el error.
"""
import asyncio
import sys

from asn1crypto import crl, ocsp, pem, x509
from pyhanko.pdf_utils.reader import PdfFileReader
from pyhanko_certvalidator import CertificateValidator, ValidationContext

lector = PdfFileReader(open(sys.argv[1], "rb"))
dss = lector.root["/DSS"]
certs = [x509.Certificate.load(o.get_object().data) for o in dss.get("/Certs", [])]
ocsps = [ocsp.OCSPResponse.load(o.get_object().data) for o in dss.get("/OCSPs", [])]
crls = [crl.CertificateList.load(o.get_object().data) for o in dss.get("/CRLs", [])]
datos = open(sys.argv[2], "rb").read()
raiz = x509.Certificate.load(pem.unarmor(datos)[2] if pem.detect(datos) else datos)
ctx = ValidationContext(trust_roots=[raiz], other_certs=certs, ocsps=ocsps, crls=crls,
                        allow_fetching=False, revocation_mode="require")
finales = [c for c in certs if not c.ca and "ocsp_signing" not in (c.extended_key_usage_value.native if c.extended_key_usage_value else [])]
fallas = 0
for c in finales:
    try:
        asyncio.run(CertificateValidator(c, validation_context=ctx).async_validate_usage(set()))
        print("válido sin red:", c.subject.human_friendly)
    except Exception as e:  # noqa: BLE001
        fallas += 1
        print("FALLA:", c.subject.human_friendly, repr(e))
print(f"{len(certs)} certificados, {len(ocsps)} OCSP, {len(crls)} CRL")
print("DSS OK" if fallas == 0 and finales else "DSS INCOMPLETO")
sys.exit(1 if fallas or not finales else 0)
