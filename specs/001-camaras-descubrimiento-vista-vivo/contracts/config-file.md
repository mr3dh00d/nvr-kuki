# Contrato: archivo de configuración

**Ruta**: `%APPDATA%\nvr-kuki\cameras.json` (en tests: ruta temporal inyectada).
**Codificación**: UTF-8, JSON. **Escritura**: atómica (`cameras.json.tmp` + `rename`).

```json
{
  "version": 1,
  "cameras": [
    {
      "device_id": "urn:uuid:3f2a9c1e-0000-0000-0000-001122334455",
      "name": "Entrada",
      "service_url": "http://192.168.1.64:80/onvif/device_service",
      "username": "admin",
      "password_protected": "<base64 del blob DPAPI>",
      "grid_uri": "rtsp://192.168.1.64:554/Streaming/Channels/102",
      "full_uri": "rtsp://192.168.1.64:554/Streaming/Channels/101",
      "codec": "h264"
    }
  ]
}
```

## Reglas

- `version` es obligatorio. Una versión mayor que la conocida se rechaza sin tocar el archivo (se informa y se
  arranca vacío en memoria, **sin sobrescribir**).
- La contraseña **nunca** aparece en claro. El campo se llama `password_protected` para que una contraseña en claro
  no pueda pasar por error: si el campo no se puede descifrar, la cámara se carga en estado
  `AuthFailed` y se le pide la contraseña de nuevo.
- Las URLs RTSP **no** llevan usuario ni contraseña; las credenciales se agregan en memoria al conectar.
- `device_id` es único; si hay duplicados al leer, gana el primero y se informa.
- Un archivo ilegible o con JSON inválido se renombra a `cameras.json.bak-AAAAMMDD-HHMMSS` y la app arranca
  con lista vacía y un aviso en español (spec, casos límite).
- Campos desconocidos se conservan al guardar (compatibilidad hacia adelante dentro de la misma `version`).
- Límite: máximo 16 cámaras.
