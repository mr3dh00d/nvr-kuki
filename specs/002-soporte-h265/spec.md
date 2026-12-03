# Feature Specification: Soporte de cámaras con video H.265

**Feature Branch**: `002-soporte-h265`

**Created**: 2026-12-03

**Status**: Draft

**Input**: User description: "Soporte de cámaras que transmiten video H.265 (HEVC). Hoy la app solo decodifica H.264 y rechaza las cámaras H.265 con 'La cámara no ofrece video en formato compatible'. La cámara real de la familia (Yoosee, sin ONVIF, agregada por IP con el plan B RTSP en /onvif1 y /onvif2) transmite solo H.265, confirmado por un agente en el PC Windows. Objetivo: que esas cámaras se agreguen y se vean en vivo en la cuadrícula y ampliadas igual que las H.264, en el mismo PC antiguo con Windows 7/8/10, sin internet, sin instalar nada aparte (un solo ejecutable) y sin transcodificar. Debe mantenerse la degradación por carga existente (bajar fps) porque decodificar H.265 cuesta más CPU. Decisión del usuario: decodificador libde265 incrustado (no ffmpeg); primero un prototipo que el agente en Windows corra contra la cámara real midiendo CPU. Fuera de alcance: grabación, audio, H.265 por hardware."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Ver en vivo una cámara que transmite en H.265 (Priority: P1)

La cámara de la casa (Yoosee) solo transmite video en H.265, un formato más nuevo y comprimido. Hoy la aplicación la
rechaza con "La cámara no ofrece video en formato compatible". El usuario quiere agregarla y verla en la cuadrícula y
ampliada exactamente igual que una cámara H.264, sin configurar nada distinto.

**Why this priority**: es la única cámara real de la familia que hoy no funciona; sin esto la aplicación no sirve para
ella.

**Independent Test**: agregar por IP una cámara que solo emite H.265 con sus credenciales correctas y comprobar que
queda guardada y que su video en movimiento aparece en la cuadrícula y al ampliarla.

**Acceptance Scenarios**:

1. **Given** una cámara de la red local que solo transmite H.265, **When** el usuario la agrega (por búsqueda o por IP) con usuario y contraseña correctos, **Then** la cámara queda guardada como lista para usar, sin mensaje de formato incompatible.
2. **Given** una cámara H.265 guardada, **When** el usuario abre la vista en vivo, **Then** su recuadro muestra video en movimiento con su nombre y estado, igual que una cámara H.264.
3. **Given** una cámara H.265 en la cuadrícula, **When** el usuario hace clic en su recuadro, **Then** la ve ampliada en la mejor calidad que ofrece la cámara y puede volver a la cuadrícula.
4. **Given** cámaras H.264 y H.265 guardadas a la vez, **When** el usuario abre la vista en vivo, **Then** todas se ven al mismo tiempo y el fallo o la reconexión de una no afecta a las demás.
5. **Given** una cámara H.265 que pierde señal, **When** vuelve a estar disponible, **Then** se reconecta sola, igual que una H.264.

---

### User Story 2 - El equipo antiguo sigue respondiendo con cámaras H.265 (Priority: P2)

Mostrar video H.265 exige más al equipo que H.264. En el PC antiguo de la casa, la aplicación debe seguir respondiendo
y, si no da abasto, bajar la fluidez del video y avisarlo, como ya hace con H.264.

**Why this priority**: sin esto la cámara se vería pero el equipo podría quedar lento o congelado, lo que anula el
beneficio de la historia 1.

**Independent Test**: con la cámara H.265 en la cuadrícula del PC de la familia, medir el uso de procesador y la
respuesta a los clics, y forzar carga para ver que se reduce la fluidez con aviso en vez de congelarse.

**Acceptance Scenarios**:

1. **Given** la cámara H.265 en la cuadrícula del PC de la familia, **When** el usuario usa la aplicación, **Then** responde a los clics en menos de 1 segundo.
2. **Given** el equipo no alcanza a mostrar todas las imágenes, **When** hay cámaras H.265 en la cuadrícula, **Then** la aplicación baja la cantidad de imágenes por segundo y muestra el aviso existente, sin congelarse.

---

### User Story 3 - Elegir el formato más liviano cuando la cámara ofrece ambos (Priority: P3)

Algunas cámaras ofrecen el mismo video en H.264 y en H.265. Como H.264 cuesta menos al equipo, la aplicación debe
preferirlo cuando existe, sin que el usuario tenga que decidir.

**Why this priority**: mejora el rendimiento en equipos antiguos, pero no bloquea a nadie: la historia 1 ya permite
ver la cámara.

**Independent Test**: agregar una cámara que ofrece perfiles H.264 y H.265 y comprobar que se guardan los H.264.

**Acceptance Scenarios**:

1. **Given** una cámara que ofrece H.264 y H.265 en calidades equivalentes, **When** el usuario la agrega, **Then** se usa H.264.
2. **Given** una cámara que ofrece H.264 solo en calidad reducida y H.265 en calidad principal, **When** el usuario la agrega, **Then** la cuadrícula usa la calidad reducida H.264 y la vista ampliada usa la mejor calidad disponible.

---

### Edge Cases

- Una cámara que transmite un formato que no es H.264 ni H.265 (p. ej. MJPEG) sigue rechazándose con el mensaje en español actual.
- Datos de video H.265 dañados o incompletos (p. ej. por una red Wi-Fi débil): el recuadro muestra "sin señal" o se recupera solo, sin cerrar la aplicación ni afectar a las demás cámaras.
- Una cámara cambia de formato después de guardada (p. ej. tras una actualización de firmware o porque el usuario la pasó a H.264): sigue viéndose sin volver a agregarla.
- Una cámara H.265 de muy alta resolución (p. ej. 4K) en un equipo que no alcanza ni a la fluidez mínima: la aplicación sigue respondiendo, usa la calidad reducida en la cuadrícula y mantiene el aviso de carga.
- Cámaras guardadas con la versión anterior siguen funcionando sin volver a agregarlas.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: La aplicación MUST aceptar al agregar una cámara (por búsqueda, por IP y por el camino sin ONVIF) cuyo video sea H.265, en lugar de rechazarla como incompatible.
- **FR-002**: La aplicación MUST mostrar las cámaras H.265 en vivo en la cuadrícula y ampliadas con el mismo comportamiento que las H.264: nombre, estados (con señal, conectando, sin señal), reconexión automática y aislamiento de fallos.
- **FR-003**: Cuando una cámara ofrece el mismo nivel de calidad en H.264 y en H.265, la aplicación MUST preferir H.264.
- **FR-004**: La aplicación MUST NOT recodificar el video: lo decodifica solo para mostrarlo.
- **FR-005**: La aplicación MUST seguir distribuyéndose como un solo ejecutable, sin instalar componentes adicionales y sin internet, en Windows 7 SP1, 8, 8.1 y 10.
- **FR-006**: La degradación por carga existente (bajar imágenes por segundo y avisar) MUST aplicarse a las cámaras H.265 igual que a las H.264.
- **FR-007**: Los formatos distintos de H.264 y H.265 MUST seguir rechazándose con un mensaje claro en español que indique qué puede hacer el usuario.
- **FR-008**: Las cámaras guardadas con la versión anterior MUST seguir funcionando sin cambios; el archivo de configuración existente MUST seguir leyéndose.
- **FR-009**: Datos de video H.265 dañados MUST NOT cerrar la aplicación ni afectar a otras cámaras; la cámara afectada se recupera sola o queda "sin señal" y se reintenta.

### Key Entities

- **Cámara guardada**: igual que en la versión anterior; su selección de video registra ahora si cada calidad es H.264 o H.265.
- **Formato de video**: H.264 o H.265; cualquier otro se rechaza.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: La cámara Yoosee de la familia se agrega y su video aparece en la cuadrícula en menos de 10 segundos desde que se abre la aplicación.
- **SC-002**: En el PC de la familia, con la cámara H.265 en la cuadrícula, la aplicación responde a los clics en menos de 1 segundo y el video se mantiene en al menos 10 imágenes por segundo.
- **SC-003**: En el PC de la familia, mostrar la cámara H.265 en la cuadrícula usa como máximo la mitad del procesador.
- **SC-004**: Con cámaras H.264 y H.265 mezcladas, las H.264 mantienen la misma fluidez que sin la cámara H.265 mientras el equipo no esté saturado.
- **SC-005**: El ejecutable sigue siendo un único archivo de menos de 15 MB que funciona sin instalar nada más.
- **SC-006**: Cuando una cámara H.265 pierde señal y vuelve, reaparece en menos de 30 segundos sin intervención del usuario.

## Assumptions

- Esta feature reemplaza el supuesto de la versión 1 de que las cámaras solo H.265 se rechazan.
- El decodificador se incrusta en el ejecutable; el usuario eligió libde265 frente a ffmpeg (decisión del 2026-12-03).
- Antes de la implementación completa se hace un prototipo que un agente en el PC Windows de la familia corre contra la cámara real, midiendo el uso de procesador. Si no cumple SC-002/SC-003, se revisa el enfoque antes de seguir.
- El PC de la familia es el de referencia para SC-002 y SC-003; sus características se registran al correr el prototipo.
- Las cámaras H.265 se conectan con los mismos métodos que las H.264 (ONVIF o el camino sin ONVIF de la versión 1).
- Fuera de alcance: grabación, audio, decodificación por hardware y transcodificación.
