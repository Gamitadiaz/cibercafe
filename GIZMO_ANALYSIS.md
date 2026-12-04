# Análisis Técnico: Gizmo Server 3.0 → Reemplazo en Rust

## 1. Resumen de Gizmo Server

| Aspecto | Detalle |
|---------|---------|
| Versión | 3.0.108.0 (NETProjects) |
| Runtime | .NET 10.0 + ASP.NET Core |
| DLL principal | GizmoService.dll — 30.31 MB, 6,170 tipos, 26,962 métodos |
| DB ORM | Entity Framework Core (MSSQL + PostgreSQL) |
| API REST | 1,592 modelos, 7,034 propiedades |
| Esquema DB | 445 entidades, 2,433 campos, 4,122 métodos |
| UI Web | ASP.NET Core Razor + Blazor |

---

## 2. Dominios Funcionales Descubiertos (445 entidades)

### 2.1 Gestión de PCs / Hosts (core del cibercafé)
- **Host** (17 campos) — PC individual, estado, conexión
- **HostComputer** — specs del hardware
- **HostEndpoint** — punto de red
- **HostGroup** (22 campos) — agrupación de PCs (zonas, salas)
- **HostLayoutGroup/Layout** — layout visual del mapa de PCs
- **HostGroupWaitingLine** — cola de espera por grupo
- **DeviceHost, Device, DeviceHdmi** — periféricos conectados

### 2.2 Usuarios y Autenticación
- **User** (30 campos) — usuario base
- **UserMember** (31 campos) — miembro registrado (nombre, email, teléfono, fecha nacimiento, dirección, saldo, puntos)
- **UserGuest** — usuario invitado
- **UserOperator** (14 campos) — operador/admin
- **UserCredential** — credenciales de login
- **UserGroup** (31 campos) — grupos de usuarios con configuración de precios, permisos, límites
- **UserSession** (21 campos) — sesión activa de usuario
- **UserSessionChange** — historial de cambios de sesión
- **UserAgreement/State** — acuerdos de uso (TOS)
- **UserNote** — notas sobre usuarios
- **UserPermission/Set** — permisos granulares
- **UserPicture** — foto de perfil
- **UserCreditLimit** — límite de crédito
- **UserApiKey** — claves API por usuario
- **UserAttribute** — atributos custom
- **UserChannel** — canales de notificación
- **UserMemberDisableEntry/Reason** — bloqueo de cuentas
- **Verification, VerificationEmail, VerificationMobilePhone** — verificación por email/SMS
- **VerificationMethod** — métodos de verificación configurables

### 2.3 Facturación y Tarifas
- **BillProfile** — perfil de facturación
- **BillRate** (13 campos) — tarifa por tiempo (precio/hora, mínimo, redondeo)
- **BillRateStep** — escalones de tarifa progresiva
- **BillRatePeriodDay/DayTime** — tarifas por horario/día
- **UsageRate** — tarifa de uso actual
- **UsageSession** (19 campos) — sesión de uso con duración, costo
- **UsageTime/TimeFixed** — tiempo consumido

### 2.4 Productos y Punto de Venta
- **ProductBase** (30 campos) — producto base
- **Product** — producto vendible
- **ProductBundle** — paquete/combo
- **ProductGroup** — categorías de productos
- **ProductTime** (16 campos) — producto de tiempo (paquete de horas)
- **ProductOrder** (29 campos) — orden de compra
- **ProductOrderDiscount** — descuento aplicado a orden
- **ProductTax** — impuesto por producto
- **ProductImage** — imágenes
- **ProductUserPrice** — precio por grupo de usuario
- **ProductPeriod/Day/DayTime** — disponibilidad por horario
- **BundleProduct** — producto dentro de un bundle
- **Stock** — inventario
- **StockTransaction** — movimientos de stock
- **StockCount/Entry** — conteo físico de inventario

### 2.5 Pagos y Caja
- **Payment** (19 campos) — pago realizado
- **PaymentMethod** (13 campos) — método de pago (efectivo, tarjeta, online)
- **PaymentIntent** (26 campos) — intención de pago (pre-autorización)
- **PaymentReceipt** — recibo
- **Register** (20 campos) — caja registradora
- **RegisterTransaction** (12 campos) — movimiento de caja
- **DepositPayment** (18 campos) — depósito a cuenta de usuario
- **DepositTransaction** — transacción de depósito
- **Invoice** (24 campos) — factura
- **InvoiceLine** (31 campos) — línea de factura (producto, sesión, tiempo, reservación)
- **InvoicePayment** — pago vinculado a factura
- **Refund** (13 campos) — reembolso
- **FiscalReceipt** — recibo fiscal
- **MonetaryUnit** — unidad monetaria

### 2.6 Descuentos y Promociones
- **Discount** (12 campos) — descuento configurable
- **DiscountGroup** — grupo de descuentos
- **DiscountPeriod/Day/DayTime** — vigencia por horario
- **Promotion** — promoción (periodo, límite, códigos)
- **PromotionCode** — códigos promocionales
- **PromotionDiscount** — descuento de promoción
- **PromotionLimit** — límites de uso
- **Coupon** — cupones
- **Target/TargetGroup** — condiciones de aplicación (por producto, método de pago, perfil de facturación)

### 2.7 Aplicaciones e Instalación Remota
- **App** (20 campos) — aplicación/juego instalable
- **AppCategory** — categoría
- **AppEnterprise** — licencia enterprise
- **AppExe** (24 campos) — ejecutable con argumentos, modo ventana, monitor
- **AppExeDeployment** — despliegue a PCs
- **AppExeLicense** — licencia por ejecutable
- **AppExeMaxUser** — límite de usuarios simultáneos
- **AppExePersonalFile** — archivos personales del usuario por app
- **AppGroup** — agrupación de apps
- **AppLink** — enlaces a apps
- **AppRating** — calificación por usuarios
- **AppStat** — estadísticas de uso
- **Deployment** (11 campos) — despliegue masivo de software
- **PersonalFile** (13 campos) — archivos personales sincronizados

### 2.8 Reservaciones
- **Reservation** (25 campos) — reservación de PC/tiempo
- **ReservationHost** (13 campos) — PC reservada
- **ReservationUser** — usuario de la reservación
- **ReservationProductOrder** — productos pre-ordenados
- **PresetReservationTime** — tiempos preset de reservación

### 2.9 Control Remoto de PCs
- DLLs: `Gizmo.RemoteControl.Server`, `Gizmo.RemoteControl.Viewer`, `Gizmo.RemoteControl.Shared`
- **ClientTask** — tareas remotas (apagar, reiniciar, ejecutar)
- **TaskProcess** — ejecutar proceso remoto
- **TaskScript** — ejecutar script remoto
- **TaskNotification** — enviar notificación a PC
- **TaskJunction** — combinar tareas

### 2.10 Inventario Completo
- **Inventory** — inventario
- **InventoryAdjustment/Entry/Reason** — ajustes de inventario
- **InventoryInbound/Entry** — entradas de inventario
- **InventoryTransfer/Entry/Reason** — transferencias entre sucursales
- **InventoryDocument** — documentos de inventario

### 2.11 Sistema de Logros (Gamificación)
- **Achievement** — logro
- **AchievementChallenge** — reto
- **AchievementLadder/Level** — escalera de niveles
- **AchievementCompletion** — completación
- **AchievementChallengeReward** — recompensa (puntos, producto, tiempo)
- **AchievementFilter** — filtros por app, host, producto, día, etc.
- **PointTransaction** — transacciones de puntos

### 2.12 Multi-Sucursal
- **Branch** (51 campos!) — sucursal completa con configuración independiente
- Entidades con `*Branch`: ProductBranch, FeedBranch, NewsBranch, PromotionBranch, DiscountBranch, UserOperatorBranch

### 2.13 Turnos y Operaciones
- **Shift** (20 campos) — turno de operador
- **ShiftCount** (16 campos) — conteo de caja por turno
- **Schedule/ScheduleReport** — programación de tareas/reportes

### 2.14 Reportes y Notificaciones
- **ReportPreset** — reportes predefinidos
- **ScheduleReport/Entry/Recipient** — reportes programados por email
- **Notification/Timed/Remaining/Reservation** — notificaciones al usuario
- **Feed/News** — feeds y noticias para clientes
- **Recipient/Channel** — destinatarios de reportes

### 2.15 Seguridad
- **SecurityProfile** — perfil de seguridad para PCs
- **SecurityProfilePolicy** — políticas (bloquear taskbar, USB, etc.)
- **SecurityProfileRestriction** — restricciones específicas
- **AgeRestriction** — restricción por edad

### 2.16 Configuración y Sistema
- **Setting** — configuración global
- **Variable** — variables del sistema
- **Log/LogException** — auditoría
- **Token** — tokens de autenticación
- **Integration** — integraciones externas
- **PluginLibrary** — plugins
- **Mapping** — mapeos de datos
- **Icon** — iconos del sistema
- **Companion** — dispositivos companion

### 2.17 Pagos Online (DLLs externas)
- **Stripe.net** — pagos con tarjeta
- **Gizmo.PaymentProviders** — proveedores de pago
- **Gizmo.PointOfService** — punto de venta

### 2.18 Comunicaciones (DLLs externas)
- **Telegram.Bot** — bot de Telegram
- **MailKit** — emails
- **Gizmo.SmsProviders** — SMS
- **Gizmo.Web.Reports + Syncfusion** — reportes PDF/Excel

---

## 3. Arquitectura Propuesta en Rust

### 3.1 Stack Obligatorio (preferencias del usuario)

| Crate | Uso |
|-------|-----|
| **serde** + serde_json | Serialización de toda la capa de datos |
| **egui** (eframe) | GUI nativa, ligera, inmediata |
| **rusqlite** | Base de datos embebida (SQLite) — ideal para single-server |
| **redb** | Alternativa embebida de alto rendimiento para datos en caliente (caché de sesiones) |
| **tokio** | Runtime async para servidor y tareas concurrentes |
| **reqwest** | Cliente HTTP para integraciones externas |

### 3.2 Crates Adicionales Recomendados

| Dominio | Crate | Justificación |
|---------|-------|---------------|
| **API REST** | axum | Servidor HTTP async sobre tokio, ligero |
| **WebSocket** | tokio-tungstenite | Comunicación en tiempo real con PCs cliente |
| **Autenticación** | argon2 + jsonwebtoken | Hash de contraseñas + JWT tokens |
| **Criptografía** | ring o rustls | TLS y crypto (reemplaza BouncyCastle) |
| **Email** | lettre | Envío de emails SMTP |
| **PDF** | printpdf o genpdf | Generación de reportes PDF |
| **Excel** | rust_xlsxwriter | Exportar reportes a Excel |
| **Telegram** | teloxide | Bot de Telegram nativo en Rust |
| **Stripe** | async-stripe | Pagos con tarjeta |
| **Fecha/hora** | chrono | Manejo de fechas, zonas horarias, periodos |
| **Logging** | tracing + tracing-subscriber | Logging estructurado async |
| **Config** | toml + config | Archivos de configuración |
| **Migraciones DB** | refinery | Migraciones de esquema SQLite |
| **Validación** | validator | Validación de datos de entrada |
| **UUID** | uuid | Identificadores únicos |
| **IP/Red** | local-ip-address + tokio::net | Descubrimiento de PCs en red |
| **Remote Desktop** | — (custom) | VNC/RDP básico sobre WebSocket |
| **Imagen** | image | Procesamiento de imágenes (iconos, fotos) |
| **i18n** | fluent | Internacionalización |
| **Templates** | tera o askama | Templates para reportes/emails |

### 3.3 Arquitectura de Módulos

```
cybercafe-server/
├── Cargo.toml
├── src/
│   ├── main.rs                 # Entry point, inicialización
│   ├── config.rs               # Configuración (toml)
│   ├── db/
│   │   ├── mod.rs
│   │   ├── schema.rs           # Definición de tablas SQLite
│   │   ├── migrations/         # Migraciones con refinery
│   │   └── models.rs           # Structs con serde + rusqlite
│   ├── api/
│   │   ├── mod.rs              # Router axum
│   │   ├── auth.rs             # Login, JWT, permisos
│   │   ├── hosts.rs            # Endpoints de PCs
│   │   ├── users.rs            # Endpoints de usuarios
│   │   ├── products.rs         # Productos y POS
│   │   ├── sessions.rs         # Sesiones de uso
│   │   ├── billing.rs          # Facturación
│   │   ├── inventory.rs        # Inventario
│   │   └── reports.rs          # Reportes
│   ├── services/
│   │   ├── session_manager.rs  # Motor de sesiones (el core)
│   │   ├── billing_engine.rs   # Cálculo de tarifas
│   │   ├── payment_service.rs  # Pagos (efectivo, Stripe)
│   │   ├── host_monitor.rs     # Monitor de PCs (ping, estado)
│   │   ├── remote_control.rs   # Control remoto de PCs
│   │   ├── deployment.rs       # Despliegue de apps
│   │   ├── notification.rs     # Email, SMS, Telegram
│   │   ├── scheduler.rs        # Tareas programadas
│   │   └── reports.rs          # Generación PDF/Excel
│   ├── gui/
│   │   ├── mod.rs              # App egui principal
│   │   ├── dashboard.rs        # Vista principal: mapa de PCs
│   │   ├── pos_panel.rs        # Panel de punto de venta
│   │   ├── user_panel.rs       # Gestión de usuarios
│   │   ├── session_panel.rs    # Control de sesiones
│   │   ├── reports_panel.rs    # Reportes
│   │   ├── settings_panel.rs   # Configuración
│   │   └── widgets/            # Componentes reutilizables
│   ├── models/
│   │   ├── user.rs
│   │   ├── host.rs
│   │   ├── product.rs
│   │   ├── session.rs
│   │   ├── billing.rs
│   │   ├── payment.rs
│   │   ├── inventory.rs
│   │   └── ...
│   └── net/
│       ├── client_protocol.rs  # Protocolo servidor↔cliente
│       └── discovery.rs        # Descubrimiento de PCs en LAN
```

### 3.4 Esquema de Base de Datos Simplificado (SQLite)

Gizmo tiene 445 entidades con soporte multi-sucursal, gamificación, y lógica empresarial compleja. Para un cibercafé individual, el esquema se puede reducir drásticamente:

**Tablas Core (~30 tablas vs 445 entidades de Gizmo):**

| Tabla | Campos clave | Notas |
|-------|-------------|-------|
| users | id, username, password_hash, email, phone, group_id, balance, points, is_guest, created_at | Unifica User+UserMember+UserGuest |
| user_groups | id, name, bill_rate_id, credit_limit, security_profile_id | Simplifica UserGroup (31→8 campos) |
| operators | id, user_id, permission_set, shift_id | Operadores |
| hosts | id, name, number, group_id, ip_address, mac_address, state, current_user_id | PCs |
| host_groups | id, name, bill_profile_id, layout_data | Zonas/salas |
| sessions | id, user_id, host_id, start_time, end_time, bill_rate_id, total_cost, state | Sesión activa |
| bill_rates | id, name, price_per_hour, minimum_minutes, step_rules_json | Tarifas |
| products | id, name, category_id, price, stock_qty, barcode, image_path | Productos |
| product_categories | id, name, sort_order | Categorías |
| orders | id, user_id, operator_id, total, status, created_at | Órdenes |
| order_lines | id, order_id, product_id, quantity, unit_price, total | Detalle |
| payments | id, order_id, user_id, amount, method, reference, created_at | Pagos |
| invoices | id, user_id, order_id, session_id, total, status, fiscal_number | Facturas |
| deposits | id, user_id, amount, method, operator_id, created_at | Depósitos |
| register | id, name, operator_id, opened_at, closed_at, opening_balance | Caja |
| register_transactions | id, register_id, type, amount, reference | Movimientos |
| shifts | id, operator_id, start_time, end_time, cash_count | Turnos |
| apps | id, name, category, exe_path, args, icon_path | Apps instalables |
| app_categories | id, name | Categorías de apps |
| reservations | id, user_id, host_id, start_time, end_time, status | Reservaciones |
| discounts | id, name, type, value, start_date, end_date, rules_json | Descuentos |
| notifications | id, user_id, title, body, type, sent_at | Notificaciones |
| security_profiles | id, name, policies_json | Perfiles de seguridad |
| settings | key, value, category | Configuración global |
| logs | id, category, message, operator_id, user_id, host_id, created_at | Auditoría |

---

## 4. Features que Gizmo NO tiene (oportunidades para tu versión)

1. **Dashboard en tiempo real con métricas** — gráficas de ocupación, ingresos por hora, productos más vendidos
2. **App móvil para clientes** — reservar PC, ver saldo, hacer recarga desde el celular (API REST + app Flutter o PWA)
3. **Programa de lealtad moderno** — QR de acumulación, niveles, referidos con recompensa automática
4. **Integración con impresora térmica de tickets** — recibos directos vía ESC/POS
5. **Control parental avanzado** — filtrado web por categoría en tiempo real
6. **Sistema de torneos** — brackets, registro, tracking de puntajes para gaming
7. **Pantalla pública de disponibilidad** — monitor en recepción mostrando PCs libres
8. **Notificaciones push al operador** — alertas cuando un usuario está por terminar tiempo
9. **Backup automático a la nube** — SQLite backup incremental a S3/B2
10. **Reporte de consumo eléctrico** — estimado por PC encendida, costo operativo

---

## 5. Fases de Desarrollo Recomendadas

### Fase 1 — MVP (4-6 semanas)
- [ ] Esquema SQLite + migraciones
- [ ] GUI egui: mapa de PCs con estados (libre/ocupado/reservado)
- [ ] Login de operador
- [ ] Iniciar/detener sesión de usuario en PC
- [ ] Tarifas por tiempo (hora/minuto)
- [ ] Cobro en efectivo

### Fase 2 — POS y Usuarios (3-4 semanas)
- [ ] Registro de usuarios (nombre, teléfono)
- [ ] Punto de venta: productos, órdenes
- [ ] Saldo/depósitos de usuarios
- [ ] Turnos de operador + conteo de caja
- [ ] Reportes básicos (ventas del día, sesiones)

### Fase 3 — Red y Control (3-4 semanas)
- [ ] Descubrimiento de PCs en LAN
- [ ] Cliente ligero para PCs (bloqueo de pantalla, login)
- [ ] Control remoto: apagar, reiniciar, enviar mensaje
- [ ] Despliegue de apps a PCs

### Fase 4 — Avanzado (4-6 semanas)
- [ ] Reservaciones
- [ ] Descuentos y promociones
- [ ] Notificaciones (email, Telegram)
- [ ] Reportes PDF/Excel
- [ ] Pagos con tarjeta (Stripe)
- [ ] API REST completa

### Fase 5 — Diferenciadores (ongoing)
- [ ] Dashboard de métricas en tiempo real
- [ ] App móvil para clientes
- [ ] Sistema de torneos
- [ ] Pantalla pública de disponibilidad
- [ ] Features custom que necesites

---

## 6. Comparativa de Peso

| Componente | Gizmo (.NET) | Tu versión (Rust) estimado |
|-----------|-------------|---------------------------|
| Servidor | ~150 MB (DLLs + runtime) | ~15-25 MB (binario estático) |
| Runtime | .NET 10 (~80 MB) | Incluido en binario |
| Base de datos | MSSQL/PostgreSQL (~500 MB+) | SQLite (~1 MB, embebido) |
| RAM en reposo | ~200-500 MB | ~20-50 MB |
| **Total disco** | **~750 MB+** | **~25 MB** |

---

## 7. Próximos Pasos

1. Inicializar proyecto Rust con `cargo init`
2. Configurar dependencias en Cargo.toml
3. Definir esquema SQLite y migraciones
4. Comenzar con la GUI egui del dashboard de PCs
5. Implementar el motor de sesiones (el corazón del sistema)
