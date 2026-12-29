# Perfiles y tus datos

Un perfil es un lugar separado para tu material de estudio. Usa uno para cada persona o propósito, como trabajo y escuela.

Los perfiles no tienen contraseña: cualquiera que use tu cuenta del equipo puede abrirlos.

## Trabaja con perfiles

- Abre **Gestionar perfiles** desde el selector de perfil para ver todos.
- Cada tarjeta muestra cuánto guarda el perfil, cuándo lo estudiaste por última vez y su carpeta. Un perfil marcado como no disponible perdió su carpeta o su archivo: vuelve a conectar la unidad o quítalo de la lista.
- Una carpeta sincronizada por Dropbox, iCloud o similar puede dañar un perfil mientras está abierto. Cambia a otro perfil antes de que se sincronice.
- Elige **Nuevo perfil**, escribe un nombre y elige **Crear**. Un perfil nuevo empieza vacío y se abre de inmediato. Para guardar sus archivos en otro lugar, usa antes **Elegir dónde guardarlo…**.
- Elige **Abrir una carpeta de perfil…** para añadir un perfil que ya tienes en una carpeta. Elige la carpeta, revísala y elige **Añadir perfil**. Abre solo carpetas hechas por ti o de confianza: el código que contienen puede ejecutarse sin preguntar.
- Usa el lápiz de un perfil para **Renombrar** el perfil. **Quitar de la lista** lo saca de la lista, y su carpeta y sus archivos se quedan donde están. El perfil abierto no se puede quitar.
- Elige **Cambiar** para abrir otro perfil.
- Pulsa la estrella de un perfil (**Usar como predeterminado**) para abrirlo cada vez que la app inicie.
- Un perfil guardado por una versión más nueva de la app lo indica en su tarjeta. Actualiza la app para abrirlo. No se cambia nada en él.
- Un perfil o copia de seguridad creado por una versión de desarrollo anterior al primer lanzamiento no se puede abrir. Sus archivos se dejan como estaban.

## Tus datos

- Todo se guarda en tu computadora, en una carpeta para cada perfil. La app no necesita cuenta. Si guardas un perfil en una carpeta que otro programa sincroniza por internet, ese programa lo copiará.

## Respalda y restaura

- En **Gestionar perfiles**, elige **Respaldar…** en un perfil, marca **Un archivo zip** o **Una carpeta** y elige dónde guardarlo. Copiar a mano la carpeta de un perfil con la app abierta puede dejar fuera cambios recientes, así que usa **Respaldar…**.
- Para detener un respaldo en curso, elige **Cancelar** a su lado. No se guarda nada.
- El respaldo no está cifrado: quien pueda abrirlo podrá leerlo. Una carpeta que se sincroniza por internet lo sube.
- Elige **Restaurar un respaldo…** y luego el archivo zip o la carpeta. Mira lo que contiene y elige **Restaurar**. Se convierte en un perfil nuevo, y tus otros perfiles no cambian.
- Restaura solo respaldos hechos por ti o de confianza: el código que contienen puede ejecutarse sin preguntar.
- Los agentes de IA no pueden usar un perfil restaurado hasta que lo permitas. Un agente configurado para el original sigue usando el original.

## Una copia con un cambio sin terminar

Una carpeta o un zip copiado mientras se escribía un cambio no se puede abrir ni restaurar. Si aún tienes el original, ábrelo en la app, cierra la app y vuelve a copiarlo.

Si esta es tu única copia, y es tuya, puedes deshacer tú mismo el cambio sin terminar. Lo que se estaba guardando en ese momento se pierde:

1. Si es un zip, descomprímelo.
2. Haz una segunda copia de toda la carpeta y guárdala aparte. No borres ni muevas ningún archivo de ella, incluido el que termina en `-journal`.
3. Instala la herramienta gratuita de línea de comandos de SQLite, `sqlite3`, si tu ordenador no la tiene.
4. En una terminal, entra en la carpeta que contiene `profile.db` y `profile.db-journal` y ejecuta `sqlite3 profile.db "PRAGMA integrity_check;"`. Deshace el cambio y debe responder `ok`, y el archivo que termina en `-journal` desaparece.
5. Abre la carpeta o restáurala de nuevo. Si `sqlite3` responde otra cosa, conserva tu segunda copia.

## Cuándo se conecta la app a internet

La app solo se conecta a internet en los casos siguientes. El sitio contactado ve tu dirección de red y lo que se pidió. La app nunca envía tus notas.

- Títulos e imágenes de los videos: cuando hay en pantalla una nota con un video, la app se los pide al sitio del video (YouTube, Vimeo, Dailymotion o Rumble). Ocurre solo, sin ningún clic. Viene activado. Para detenerlo, desactiva **Mostrar títulos e imágenes de los videos** en **Ajustes**, en **Privacidad**.
- Reproducir un video: el reproductor de YouTube, Vimeo o Rumble se conecta con ese sitio y, en YouTube, con Google. El reproductor también puede contactar otros servicios propios.
- **Transcripción**: bajo un video de YouTube, la app le pide el texto a YouTube.
- **Descargar y comprobar**: al importar un estudio, la app lo descarga de GitHub.
- Abrir el navegador: un video de Dailymotion y las páginas del proyecto y de su autor en GitHub.

La app no llama a ninguna IA. Un agente de IA que conectes, o un chat en el que pegues algo, puede enviar lo que lee o lo que pegas a su propio servicio.

## Dónde está lo que eliminas

- Lo que eliminas se queda en la **Papelera** del perfil hasta que elijas **Eliminar definitivamente** o **Vaciar la Papelera**. Nada se vacía solo.
- La eliminación definitiva no alcanza las copias hechas antes: los respaldos que hiciste, las copias en la carpeta del perfil, carpetas que copiaste, exportaciones o copias de otro programa. Pueden seguir teniendo el texto.
