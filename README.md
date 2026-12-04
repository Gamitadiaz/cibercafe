# CiberCafe

Sistema de administracion para cibercafes, desarrollado en Rust. Un solo binario que funciona como **servidor (admin)** o **cliente (PC)**, con panel web integrado para acceso remoto.

Inspirado en Gizmo Server 3.0, pero como un binario unico y ligero.

## Capturas

| Panel de PCs | Punto de Venta |
|---|---|
| Grid de equipos por zona con estado en tiempo real | Catalogo de productos, carrito y cobro |

| Pantalla de Bloqueo (Cliente) | Selector de Modo |
|---|---|
| Fullscreen sin bordes, se desbloquea al iniciar sesion | Elige Servidor o Cliente al ejecutar |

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
- **Autenticacion**: login con token Bearer, cambio de contrasena
- 6 pestanas: PCs, Punto de Venta, Usuarios, Reportes, Historial, Admin
- Sesiones con tiempo limite (prepaid)
- Historial de sesiones con filtro por fecha
- Panel Admin: CRUD de tarifas, productos y operadores
- Auto-refresh cada 3 segundos
- Accesible desde cualquier dispositivo en la red local
- UI oscura responsive con tema cyberpunk

### Modo Cliente (PC)
- Pantalla de bloqueo fullscreen (sin bordes, sin barra de titulo)
- **Modo kiosko**: ventana siempre al frente cuando bloqueada, no se puede cerrar
- Se desbloquea automaticamente cuando el admin inicia sesion
- Se bloquea de nuevo cuando la sesion termina
- Contador de tiempo restante para sesiones con limite
- **Aviso 5 min antes** de que termine la sesion (visual + sonido)
- Auto-fin de sesion cuando se agota el tiempo prepagado
- Polling cada 3 segundos al servidor via API REST
- Configuracion local guardada en `client_config.json`
- Auto-inicio en Windows: `cybercafe.exe --install-autostart`

### Sistema
- Backup automatico de base de datos cada hora (conserva ultimos 10)
- Backup al iniciar el servidor
- Notificaciones de sonido en Windows

## Stack Tecnologico

| Componente | Tecnologia |
|---|---|
| Lenguaje | Rust 2024 |
| GUI Desktop | eframe / egui 0.31 |
| Base de datos | SQLite (rusqlite 0.34, WAL mode) |
| Servidor web | axum 0.8 + tokio |
| Cliente HTTP | ureq 2 |
| Hashing | Argon2 |
| Precision monetaria | rust_decimal |

## Arquitectura

```
main.rs             Selector de modo + lanzador
  |
  |-- Modo Servidor (--server)
  |     |-- Hilo principal: eframe GUI (escritorio admin)
  |     |-- Hilo secundario: axum web server (puerto 8080)
  |
  |-- Modo Cliente (--client)
  |     |-- eframe GUI (pantalla de bloqueo/sesion)
  |     |-- Hilo secundario: polling al servidor cada 3s
  |
  |-- db.rs           Acceso a SQLite (12 tablas)
  |-- models.rs       Structs y enums de datos
  |-- billing.rs      Motor de facturacion
  |-- gui/            Interfaz del servidor (admin)
  |     |-- mod.rs        App principal y logica
  |     |-- dashboard.rs  Grid de PCs y top bar
  |     |-- panels.rs     Panel lateral y dialogos
  |     |-- pos.rs        Punto de venta
  |     |-- reports.rs    Reportes y usuarios
  |-- client/         Interfaz del cliente (PC)
  |     |-- mod.rs        App cliente, polling, config
  |     |-- screens.rs    Pantallas: config, bloqueo, sesion
  |-- web.rs          API REST (14 endpoints)
  |-- web_ui.html     Dashboard web embebido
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

### Selector de modo

Al ejecutar sin argumentos aparece una ventana para elegir:

```bash
./target/release/cybercafe
```

O directamente con flags:

```bash
cybercafe.exe --server    # Modo servidor (PC del mostrador)
cybercafe.exe --client    # Modo cliente (PC del cibercafe)
```

### Modo Servidor (Admin)

Inicia la aplicacion de escritorio + el servidor web en `http://localhost:8080`.

**Credenciales por defecto:** `admin` / `admin`

### Modo Cliente (PC)

1. **Primera vez:** aparece pantalla de configuracion
   - Ingresa la IP del servidor (ej: `192.168.1.100`)
   - Ingresa el puerto (por defecto `8080`)
   - Click en "Buscar equipos en el servidor"
   - Selecciona que PC es esta maquina (PC-1, PC-2, etc.)
   - Click en "Guardar y Conectar"
2. **Despues:** inicia directo en pantalla de bloqueo
3. **Cuando el admin inicia sesion** desde el servidor, la pantalla se minimiza y el usuario puede usar la PC
4. **Cuando la sesion termina**, la pantalla de bloqueo vuelve

La configuracion se guarda en `client_config.json` junto al ejecutable.

### Acceso remoto (Panel Web)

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
| GET | `/api/history?date=YYYY-MM-DD` | Historial de sesiones |
| GET | `/api/rates` | Listar tarifas |
| GET | `/api/operators` | Listar operadores |
| GET | `/api/client/{host_id}` | Estado de un equipo (para cliente) |
| POST | `/api/auth/login` | Login (devuelve token) |
| POST | `/api/auth/change-password` | Cambiar contrasena |
| POST | `/api/session/start` | Iniciar sesion en equipo |
| POST | `/api/session/end` | Finalizar sesion |
| POST | `/api/sale` | Registrar venta |
| POST | `/api/topup` | Recargar saldo de usuario |
| POST | `/api/rates/create` | Crear tarifa |
| POST | `/api/rates/delete` | Eliminar tarifa |
| POST | `/api/products/create` | Crear producto |
| POST | `/api/products/delete` | Eliminar producto |
| POST | `/api/operators/create` | Crear operador |

## Despliegue en un cibercafe

1. **PC del mostrador:** ejecutar `cybercafe.exe --server`
2. **Cada PC de cliente:** copiar `cybercafe.exe` y ejecutar con `--client`
3. En cada cliente, configurar la IP del servidor y seleccionar que PC es
4. Opcionalmente, agregar `cybercafe.exe --client` al inicio automatico de Windows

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
