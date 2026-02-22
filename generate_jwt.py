#!/usr/bin/env python3
"""
Generate a valid JWT token for softtrack-server.

Uses HMAC-SHA256 signing with base64url encoding (no padding),
matching the custom implementation in softtrack-server's auth/provider.rs.
"""

import json
import hmac
import hashlib
import base64
import time
import uuid
import sys


def base64url_encode(data: bytes) -> str:
    """Base64url encode without padding (matches Rust implementation)."""
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def generate_jwt(
    user_id: str,
    secret: str,
    expires_in_secs: int = 86400,  # 24 hours
) -> str:
    # Header
    header = {"alg": "HS256", "typ": "JWT"}
    header_b64 = base64url_encode(json.dumps(header, separators=(",", ":")).encode())

    # Claims
    now = int(time.time())
    claims = {
        "sub": user_id,
        "exp": now + expires_in_secs,
        "iat": now,
    }
    payload_b64 = base64url_encode(json.dumps(claims, separators=(",", ":")).encode())

    # Signature (HMAC-SHA256)
    signing_input = f"{header_b64}.{payload_b64}"
    signature = hmac.new(
        secret.encode(), signing_input.encode(), hashlib.sha256
    ).digest()
    signature_b64 = base64url_encode(signature)

    return f"{header_b64}.{payload_b64}.{signature_b64}"


if __name__ == "__main__":
    secret = "softtrack-dev-secret-do-not-use-in-production"
    user_id = str(uuid.uuid4())

    token = generate_jwt(user_id, secret)

    print(f"User ID:  {user_id}")
    print(f"Secret:   {secret}")
    print(f"Expires:  24h from now")
    print(f"")
    print(f"JWT Token:")
    print(token)
    print(f"")
    print(f"Usage with curl:")
    print(f'  curl -H "Authorization: Bearer {token}" http://localhost:3000/api/...')
