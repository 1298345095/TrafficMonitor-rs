# Local TLS fixtures

The certificate and unencrypted PKCS#8 key are public test data for a loopback-only
TLS server. The certificate has only the DNS name `localhost`, is self-signed,
and is valid from 2020-01-01 through 2120-01-01. Tests never install it into a
Windows certificate store. Positive local tests trust it only in their own agent;
production Windows-root and hostname checks must reject it where appropriate.

Generated with OpenSSL 3.5:

```sh
MSYS2_ARG_CONV_EXCL='*' openssl req -x509 -newkey rsa:2048 -noenc -sha256 \
  -keyout localhost.key.pem -out localhost.cert.pem \
  -not_before 20200101000000Z -not_after 21200101000000Z -subj '/CN=localhost' \
  -addext 'subjectAltName=DNS:localhost' -addext 'basicConstraints=critical,CA:TRUE' \
  -addext 'keyUsage=critical,digitalSignature,keyEncipherment,keyCertSign' \
  -addext 'extendedKeyUsage=serverAuth'
```

`response.gz` is `gzip.compress(b"native TLS fixture", mtime=0)` from Python's
standard library, and checks that switching TLS does not remove GZIP support.
