# Fixtures de prueba

**Ninguna clave de este directorio se usa en producción.**

| Fichero | Contenido |
|---|---|
| `indice-prueba.json` | Índice de prueba, secuencia 1. Rail Sim Classic aparece retirado desde el inicio. |
| `indice-prueba-2.json` | Índice de prueba, secuencia 2. Revoca la fuente de Orbital Drift. |
| `indice-prueba.firmado.json` | Sobre firmado del índice 1 con la semilla de prueba. |
| `indice-prueba-2.firmado.json` | Sobre firmado del índice 2 con la semilla de prueba. |
| `semilla-prueba.txt` | Semilla Ed25519 de prueba (`[7; 32]` en base64). Solo para pruebas. |

Para regenerar los sobres:

```bash
cargo run -p catalog-tools -- firmar fixtures/indice-prueba.json fixtures/semilla-prueba.txt clave-prueba fixtures/indice-prueba.firmado.json
cargo run -p catalog-tools -- firmar fixtures/indice-prueba-2.json fixtures/semilla-prueba.txt clave-prueba fixtures/indice-prueba-2.firmado.json
```
