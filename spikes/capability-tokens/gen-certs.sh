#!/usr/bin/env bash
# Generate the key material for the spike.
#
#   ca.pem / ca.key              -> identity of the Loop "personal" (the CA)
#   <name>.pem / <name>.key      -> node/client identities signed by the Loop CA (CN = name)
#   intruder-ca.*, intruder.*    -> an identity signed by a *different* CA (must be rejected)
#
# All keys are Ed25519. The CA key also signs capability tokens (root of authority).
set -euo pipefail
OUT="${1:-certs}"
mkdir -p "$OUT"; cd "$OUT"

ca() { # name cn
  openssl genpkey -algorithm ed25519 -out "$1.key"
  openssl req -x509 -new -key "$1.key" -subj "/O=Loop/CN=$2" -days 3650 -out "$1.pem" \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign"
}

leaf() { # name ca
  openssl genpkey -algorithm ed25519 -out "$1.key"
  openssl req -new -key "$1.key" -subj "/O=Loop/CN=$1" -out "$1.csr"
  openssl x509 -req -in "$1.csr" -CA "$2.pem" -CAkey "$2.key" -CAcreateserial -days 825 -out "$1.pem" \
    -extfile <(printf "basicConstraints=CA:FALSE\nkeyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth,clientAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n")
  rm -f "$1.csr"
}

ca ca "loop-personal"
for n in office notebook cli guest; do leaf "$n" ca; done

ca intruder-ca "not-my-loop"
leaf intruder intruder-ca

rm -f ./*.srl
echo "certs written to $(pwd)"

# Raw Ed25519 public keys (hex) used by the token layer:
#   root.pub    -> verifies tokens and revocations (the Loop CA key)
#   <name>.pub  -> holder keys bound into tokens
rawpub() { openssl pkey -in "$1" -pubout -outform DER | tail -c 32 | od -An -tx1 | tr -d ' \n'; }
rawpub ca.key > root.pub
for n in office notebook cli guest intruder; do rawpub "$n.key" > "$n.pub"; done
