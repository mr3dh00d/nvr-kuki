# Feature Specification: Descubrimiento de cámaras y vista en vivo

**Feature Branch**: `001-camaras-descubrimiento-vista-vivo`

**Created**: 2026-12-02

**Status**: Draft

**Input**: User description: "Descubrir cámaras ONVIF en la red local, pedir usuario y contraseña por cámara y mostrar la vista en vivo de todas en una cuadrícula. App de escritorio para el suegro del usuario (persona no técnica), Windows 7/8/10, uso doméstico."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Encontrar las cámaras de la casa (Priority: P1)

El usuario abre la aplicación por primera vez y pulsa "Buscar cámaras". La aplicación recorre la red local y muestra una lista con las cámaras que encontró, cada una con un nombre reconocible (modelo o nombre que informa la cámara) y su dirección en la red. El usuario no necesita saber nada técnico: solo pulsar un botón y esperar.

**Why this priority**: sin encontrar las cámaras no hay nada que mostrar. Es la primera acción del usuario y el valor mínimo de la aplicación.

**Independent Test**: con una o más cámaras compatibles en la misma red, pulsar "Buscar cámaras" y verificar que todas aparecen en la lista sin duplicados. Aporta valor por sí sola: el usuario sabe qué cámaras tiene en la red.

**Acceptance Scenarios**:

1. **Given** hay tres cámaras compatibles encendidas en la red local, **When** el usuario pulsa "Buscar cámaras", **Then** la lista muestra las tres, cada una una sola vez.
2. **Given** no hay ninguna cámara compatible en la red, **When** el usuario pulsa "Buscar cámaras", **Then** la aplicación indica claramente que no encontró cámaras y sugiere revisar que estén encendidas y conectadas a la misma red, con opción de reintentar.
3. **Given** la búsqueda está en curso, **When** el usuario mira la pantalla, **Then** ve que la búsqueda está en progreso y puede cancelarla.
4. **Given** una cámara ya fue agregada antes, **When** el usuario vuelve a buscar, **Then** esa cámara aparece marcada como ya agregada y no se duplica.
5. **Given** la búsqueda no encuentra una cámara (por ejemplo porque un firewall bloquea la búsqueda), **When** el usuario escribe la dirección IP de la cámara (y opcionalmente el puerto), **Then** la cámara sigue el mismo camino que una encontrada: se piden usuario y contraseña, se comprueban y se guarda.
6. **Given** el usuario escribe una dirección inválida o fuera de la red local, **When** intenta agregarla, **Then** ve un mensaje claro en español y no se contacta esa dirección.
7. **Given** una cámara de la red local que no tiene ONVIF pero sí video RTSP (p. ej. Yoosee), **When** el usuario la agrega por IP con usuario y contraseña correctos, **Then** la cámara se guarda y se ve en vivo igual que las demás.

---

### User Story 2 - Ingresar usuario y contraseña de cada cámara (Priority: P1)

Para cada cámara encontrada, la aplicación pide usuario y contraseña. El usuario los escribe, la aplicación comprueba que funcionan y, si son correctos, la cámara queda guardada. Si son incorrectos, se le avisa con un mensaje simple y puede corregirlos. Las contraseñas quedan guardadas para no volver a pedirlas.

**Why this priority**: las cámaras no entregan video sin credenciales, así que esta historia es indispensable para llegar a la vista en vivo.

**Independent Test**: seleccionar una cámara encontrada, ingresar credenciales correctas y verificar que queda guardada y marcada como lista; repetir con credenciales incorrectas y verificar el aviso.

**Acceptance Scenarios**:

1. **Given** una cámara encontrada sin credenciales, **When** el usuario ingresa usuario y contraseña correctos, **Then** la cámara queda guardada como lista para usar.
2. **Given** una cámara encontrada, **When** el usuario ingresa credenciales incorrectas, **Then** ve un mensaje claro de que usuario o contraseña no son correctos, la cámara no se guarda y puede reintentar sin tener que buscar de nuevo.
3. **Given** una cámara guardada, **When** el usuario cierra y vuelve a abrir la aplicación, **Then** la cámara sigue guardada y no se vuelven a pedir las credenciales.
4. **Given** una cámara guardada, **When** el usuario cambia su contraseña (por ejemplo porque la cambió en la cámara), **Then** la aplicación acepta la nueva contraseña y reemplaza la anterior.
5. **Given** una cámara guardada, **When** el usuario la elimina, **Then** desaparece de la aplicación junto con sus credenciales.
6. **Given** el usuario escribe una contraseña, **When** mira el campo, **Then** la contraseña aparece oculta, con opción de mostrarla.

---

### User Story 3 - Ver todas las cámaras en vivo en una cuadrícula (Priority: P1)

Con las cámaras agregadas, el usuario abre la pantalla principal y ve el video en vivo de todas ellas a la vez, ordenado en una cuadrícula que se adapta a la cantidad de cámaras y al tamaño de la ventana. Cada recuadro muestra el nombre de la cámara. Si una cámara no responde, su recuadro lo indica y el resto sigue funcionando.

**Why this priority**: es el propósito del producto: ver las cámaras de la casa de un vistazo.

**Independent Test**: con varias cámaras guardadas, abrir la vista en vivo y verificar que todas muestran video actualizándose y que apagar una no afecta a las demás.

**Acceptance Scenarios**:

1. **Given** hay cuatro cámaras guardadas y funcionando, **When** el usuario abre la vista en vivo, **Then** ve las cuatro en una cuadrícula, cada una con su nombre y video en movimiento.
2. **Given** la vista en vivo está abierta, **When** una cámara se desconecta, **Then** su recuadro muestra un aviso de "sin señal" y las demás cámaras siguen mostrando video sin interrupciones.
3. **Given** una cámara estaba sin señal, **When** vuelve a estar disponible, **Then** la aplicación la reconecta sola, sin que el usuario haga nada.
4. **Given** la vista en vivo está abierta, **When** el usuario cambia el tamaño de la ventana o la pone en pantalla completa, **Then** la cuadrícula se reacomoda y los recuadros mantienen la proporción del video.
5. **Given** no hay ninguna cámara guardada, **When** el usuario abre la aplicación, **Then** ve una pantalla de bienvenida que lo guía a buscar cámaras.
6. **Given** el usuario hace clic en un recuadro, **When** la cámara tiene señal, **Then** ve esa cámara ampliada y puede volver a la cuadrícula.

---

### User Story 4 - Usar la aplicación sin conocimientos técnicos (Priority: P2)

El suegro del usuario, que no es técnico, puede abrir la aplicación y ver sus cámaras sin ayuda. Al iniciar, la aplicación va directo a la vista en vivo de las cámaras ya guardadas. Todos los mensajes están en español y sin jerga.

**Why this priority**: el usuario final no es técnico y la aplicación debe poder usarse a diario sin intervención. Se prioriza después de las tres historias que dan la funcionalidad base.

**Independent Test**: con cámaras ya guardadas, abrir la aplicación y verificar que muestra la vista en vivo directamente, y revisar que todos los textos de error estén en español claro.

**Acceptance Scenarios**:

1. **Given** hay cámaras guardadas, **When** el usuario abre la aplicación, **Then** aparece directamente la vista en vivo, sin pasos intermedios.
2. **Given** ocurre un error (red caída, cámara sin respuesta), **When** la aplicación lo informa, **Then** el mensaje está en español, explica qué pasó y qué puede hacer el usuario, sin códigos ni términos técnicos.

---

### Edge Cases

- Una cámara cambia de dirección en la red (por ejemplo, al reiniciar el router): la aplicación debe volver a encontrarla y seguir usando las credenciales guardadas, sin duplicarla.
- Dos cámaras con el mismo nombre o modelo: se distinguen en la lista, por ejemplo con su dirección, y el usuario puede darles un nombre propio.
- La red está caída o el equipo no tiene conexión local: la aplicación lo informa en lugar de quedarse esperando sin mensaje.
- La búsqueda encuentra dispositivos que no son cámaras compatibles o que no exponen video: no se ofrecen como cámaras utilizables o se indican como no compatibles.
- Muchas cámaras a la vez (por ejemplo 16) en un equipo modesto: la aplicación sigue respondiendo; si no puede mostrar todas con fluidez, lo informa y reduce la carga en lugar de congelarse.
- La contraseña contiene caracteres especiales o acentos: se acepta y funciona.
- El archivo donde se guardan las cámaras está dañado o no se puede leer: la aplicación arranca igual, informa del problema y permite volver a agregar las cámaras, sin perder el resto de la configuración.
- Se cierra la aplicación mientras hay una búsqueda en curso: se cancela limpiamente.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: La aplicación MUST permitir al usuario iniciar una búsqueda de cámaras en su red local con una sola acción.
- **FR-002**: La búsqueda MUST limitarse a la red local del equipo y MUST NOT dirigirse a direcciones fuera de ella.
- **FR-003**: La aplicación MUST listar las cámaras encontradas sin duplicados, mostrando para cada una un nombre identificable y su dirección en la red.
- **FR-004**: La aplicación MUST mostrar el progreso de la búsqueda, permitir cancelarla e indicar claramente cuando termina sin resultados.
- **FR-005**: La aplicación MUST pedir usuario y contraseña por cada cámara, y MUST NOT probar credenciales por defecto ni adivinar contraseñas.
- **FR-006**: La aplicación MUST comprobar las credenciales ingresadas contra la cámara antes de guardarla, e informar con un mensaje claro si son incorrectas.
- **FR-007**: La aplicación MUST guardar las cámaras y sus credenciales entre sesiones, y las contraseñas MUST guardarse cifradas, nunca en texto legible.
- **FR-008**: Las contraseñas MUST NOT aparecer en registros, mensajes de error ni pantallas (salvo que el usuario pida mostrarla mientras la escribe).
- **FR-009**: El usuario MUST poder renombrar, actualizar las credenciales de y eliminar una cámara guardada; al eliminarla se borran también sus credenciales.
- **FR-010**: La aplicación MUST mostrar el video en vivo de todas las cámaras guardadas simultáneamente en una cuadrícula que se adapta a la cantidad de cámaras y al tamaño de la ventana.
- **FR-011**: Cada recuadro de la cuadrícula MUST mostrar el nombre de la cámara y su estado (con señal, conectando, sin señal).
- **FR-012**: El fallo de una cámara MUST NOT afectar la visualización de las demás.
- **FR-013**: La aplicación MUST reconectar automáticamente las cámaras que pierden señal, sin intervención del usuario.
- **FR-014**: El usuario MUST poder ampliar una cámara de la cuadrícula y volver a ella.
- **FR-015**: Si hay cámaras guardadas, la aplicación MUST abrir directamente en la vista en vivo; si no hay ninguna, MUST mostrar una pantalla de bienvenida que guíe a buscarlas.
- **FR-016**: Todos los textos y mensajes de error MUST estar en español, sin jerga técnica, e indicar qué puede hacer el usuario.
- **FR-017**: La aplicación MUST funcionar en Windows 7 SP1, 8, 8.1 y 10, sin conexión a internet y sin depender de un navegador.
- **FR-018**: La aplicación MUST seguir respondiendo (sin congelarse) durante la búsqueda y mientras muestra varias cámaras; si el equipo no puede mostrar todas con fluidez, MUST informarlo y reducir la carga.
- **FR-019**: La aplicación MUST NOT enviar datos a servicios externos ni recolectar telemetría.
- **FR-020**: El usuario MUST poder agregar una cámara escribiendo su dirección IP de la red local (con puerto opcional, 80 por defecto), sin depender de la búsqueda. Solo se aceptan direcciones privadas de la LAN (mismo criterio que FR-002). El aviso de "no se encontraron cámaras" MUST mencionar esta opción.
- **FR-021**: Si al agregar una cámara (o al cambiar su contraseña) la cámara no responde como ONVIF, la aplicación MUST intentar su video directamente (RTSP, puerto 554) con las credenciales que el usuario ingresó, probando una lista corta y fija de rutas de fabricantes conocidos. MUST detenerse en cuanto la cámara rechace las credenciales (nunca prueba otras contraseñas) y MUST NOT probar más de las rutas de la lista. Decisión del usuario del 2026-12-03: su cámara (Yoosee) no se encontraba por ONVIF.

### Key Entities

- **Cámara descubierta**: dispositivo encontrado en la red local que aún no fue agregado. Tiene un nombre informado por el propio dispositivo, una dirección en la red y un identificador estable que permite reconocerla aunque cambie de dirección.
- **Cámara guardada**: cámara que el usuario agregó. Tiene el identificador estable, un nombre editable, la dirección actual y credenciales (usuario y contraseña protegida).
- **Credenciales**: usuario y contraseña que el usuario ingresó para una cámara concreta. Pertenecen a una sola cámara y nunca se muestran ni se registran.
- **Vista en vivo**: conjunto de recuadros, uno por cámara guardada, con el estado de cada una y su video en vivo.
- **Estado de la cámara**: conectando, con señal o sin señal; determina lo que muestra su recuadro.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Una persona no técnica puede encontrar y agregar su primera cámara en menos de 3 minutos, sin ayuda, en su primer uso.
- **SC-002**: Una búsqueda en una red doméstica típica termina en menos de 15 segundos y encuentra al menos el 95 % de las cámaras compatibles encendidas.
- **SC-003**: Con las cámaras ya guardadas, el video de todas aparece en la cuadrícula en menos de 10 segundos desde que se abre la aplicación.
- **SC-004**: Con hasta 8 cámaras en un equipo modesto de varios años de antigüedad, la vista en vivo se mantiene fluida y la aplicación sigue respondiendo a los clics en menos de 1 segundo.
- **SC-005**: Cuando una cámara pierde señal y vuelve, reaparece en menos de 30 segundos sin intervención del usuario, y las demás no se interrumpen.
- **SC-006**: El 100 % de los mensajes de error visibles están en español y ninguno contiene códigos técnicos ni contraseñas.
- **SC-007**: Ninguna contraseña es legible en los archivos que la aplicación guarda ni en sus registros.
- **SC-008**: La aplicación se instala y funciona en Windows 7 SP1, 8 y 10 sin requerir internet ni instalar componentes adicionales pesados.

## Assumptions

- Las cámaras son compatibles con el estándar ONVIF (descubrimiento y transmisión de video) y están en la misma red local que el equipo con la aplicación.
- La persona que usa la aplicación es el dueño o administrador legítimo de las cámaras y conoce sus credenciales; la aplicación nunca intenta obtenerlas.
- La cantidad típica de cámaras es de 1 a 8; hasta 16 es un máximo razonable para la versión inicial.
- La aplicación se usa en un solo equipo y con un solo usuario; no hay cuentas de usuario, acceso remoto ni uso desde internet.
- Grabación, reproducción de grabaciones, detección de movimiento, audio y control de cámaras (mover, acercar) quedan fuera de esta versión y tendrán sus propias especificaciones.
- Los datos de la aplicación (cámaras y credenciales) se guardan solo en el equipo local.
- La interfaz es en español; otros idiomas quedan fuera de la versión inicial.
- La cuadrícula muestra la transmisión que entrega cada cámara sin recodificarla; si una cámara ofrece varias calidades, se usa la menor adecuada para la cuadrícula y la mayor al ampliarla.
