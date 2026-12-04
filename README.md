# CiberCafe

Sistema de administracion para cibercafes, desarrollado en Rust. Aplicacion de escritorio con panel web integrado para acceso remoto.

Inspirado en Gizmo Server 3.0, pero como un binario unico y ligero.

## Capturas

| Panel de PCs | Punto de Venta |
|---|---|
| Grid de equipos por zona con estado en tiempo real | Catalogo de productos, carrito y cobro |

## Caracteristicas

### Fase 1 — Gestion de PCs
- Dashboard con grid de equipos agrupados por zona
- Inicio/fin de sesion con usuario y tarifa
- Facturacion automatica por minuto (redondeo hacia arriba)
- Login de operador con hash seguro (Argon2)
- Caja del turno en tiempo real

### Fase 2 — Punto de Venta
- Catalogo de productos por categoria (Bebidas, Snacks, Impresiones)
- Carrito de compras con descuentos
- Cobro en efectivo o saldo de usuario
- Gestion de usuarios con recarga de saldo
- Reportes diarios (sesiones, ventas, recargas, descuentos)

### Fase 3 — Panel Web
- Dashboard web completo en `http://localhost:8080`
- 4 pestanas: PCs, Punto de Venta, Usuarios, Reportes
- Auto-refresh cada 3 segundos
- Accesible desde cualquier dispositivo en la red local
- UI oscura responsive con tema cyberpunk

## Stack Tecnologico

| Componente | Tecnologia |
|---|---|
| Lenguaje | Rust 2024 |
| GUI Desktop | eframe / egui 0.31 |
| Base de datos | SQLite (rusqlite 0.34, WAL mode) |
| Servidor web | axum 0.8 + tokio |
| Hashing | Argon2 |
| Precision monetaria | rust_decimal |

## Arquitectura

```
main.rs
  |-- Hilo principal: eframe GUI (escritorio)
  |-- Hilo secundario: axum web server (puerto 8080)
  |
  |-- db.rs         Acceso a SQLite (12 tablas)
  |-- models.rs     Structs y enums de datos
  |-- billing.rs    Motor de facturacion
  |-- gui/          Modulos de la interfaz de escritorio
  |     |-- mod.rs        App principal y logica
  |     |-- dashboard.rs  Grid de PCs y top bar
  |     |-- panels.rs     Panel lateral y dialogos
  |     |-- pos.rs        Punto de venta
  |     |-- reports.rs    Reportes y usuarios
  |-- web.rs        API REST (13 endpoints)
  |-- web_ui.html   Dashboard web embebido
```

## Requisitos

- Rust 1.85+ (edicion 2024)
- Visual Studio Build Tools (MSVC) en Windows

## Instalacion

```bash
git clone https://github.com/Gamitadiaz/cibercafe.git
cd cibercafe
cargo build --release
```

El binario estara en `target/release/cybercafe.exe`.

## Uso

```bash
./target/release/cybercafe
```

Esto inicia:
1. La aplicacion de escritorio (ventana principal)
2. El servidor web en `http://localhost:8080`

**Credenciales por defecto:** `admin` / `admin`

### Acceso remoto

El panel web escucha en `0.0.0.0:8080`, accesible desde cualquier dispositivo en la red local:

```
http://<IP-DE-LA-PC>:8080
```

## API REST

| Metodo | Ruta | Descripcion |
|---|---|---|
| GET | `/` | Panel web (HTML embebido) |
| GET | `/api/status` | Estado general del sistema |
| GET | `/api/hosts` | Lista de equipos y estado |
| GET | `/api/sessions` | Sesiones activas |
| GET | `/api/products` | Catalogo de productos |
| GET | `/api/users` | Lista de usuarios |
| GET | `/api/report?date=YYYY-MM-DD` | Reporte diario |
| POST | `/api/session/start` | Iniciar sesion en equipo |
| POST | `/api/session/end` | Finalizar sesion |
| POST | `/api/sale` | Registrar venta |
| POST | `/api/topup` | Recargar saldo de usuario |

## Datos Seed

La app incluye datos iniciales listos para usar:
- 1 operador (admin/admin)
- 2 zonas (Zona A: 6 PCs, Zona B: 6 PCs)
- Tarifa estandar: $15/hora
- 1 usuario invitado
- 10 productos en 3 categorias
- 1 descuento por defecto (10%)

## Licencia

MIT
