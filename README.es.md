<div align="center">

<img src="assets/logo.png" alt="KZ Release Tracker" width="128" height="128">

# KZ Release Tracker

**Sigue la última release de los proyectos que te interesan. Un solo `.exe` pequeño y portátil, sin cuenta ni token.**

[![Última release](https://img.shields.io/github/v/release/kingpinzero/kz-release-tracker?style=flat-square&color=19f0ff&labelColor=0b1020)](https://github.com/kingpinzero/kz-release-tracker/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/kingpinzero/kz-release-tracker/ci.yml?style=flat-square&labelColor=0b1020&label=build)](https://github.com/kingpinzero/kz-release-tracker/actions/workflows/ci.yml)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-ff3ddb?style=flat-square&labelColor=0b1020)](LICENSE)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-19f0ff?style=flat-square&labelColor=0b1020)
![Rust](https://img.shields.io/badge/hecho%20con-Rust-ff3ddb?style=flat-square&labelColor=0b1020)

[English](README.md) · [Italiano](README.it.md) · **Español**

<br>

<img src="docs/screenshot.png" alt="KZ Release Tracker, tema Neon" width="860">

</div>

<br>

KZ Release Tracker es una pequeña aplicación para Windows que sigue la última release de proyectos en **GitHub, GitLab, Codeberg, Gitea / Forgejo** y servidores propios, y te avisa cuando aparece una nueva. Está pensada para quien sigue muchos proyectos a la vez (ports y recompilaciones, emuladores, herramientas) y quiere una sola lista con las novedades.

Solo lee la información de las releases: no descarga ni instala nada.

<p align="center"><a href="https://www.paypal.com/donate?business=9AU7V4X7P2UEN&no_recurring=0&currency_code=EUR&item_name=To+support+more+projects+and+development+costs.+Anything+helps%2C+even+a+coffee%21+Thanks+from+the+bottom+of+my+heart%21"><img src="https://www.paypalobjects.com/en_US/IT/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a><br>
<i>¿Te gusta? Apoya el desarrollo de este y de futuros proyectos con una donación, aunque sea un café ☕ ¡Gracias de corazón! ❤️</i></p>

## Descarga

Descarga `KZReleaseTracker.exe` de la **[última release](https://github.com/kingpinzero/kz-release-tracker/releases/latest)** y ejecútalo. No hay nada que instalar: basta Windows 10 u 11 y conexión a Internet.

> El exe no está firmado digitalmente, así que Windows SmartScreen puede avisar la primera vez (*Más información > Ejecutar de todas formas*). Para estar seguro, compara su SHA-256 con el de las notas de la release. También puedes [compilarlo tú mismo](#compilar).

## Funciones

- **Añade un proyecto** pegando su URL o `propietario/repo`. GitLab (también tu propio servidor, con grupos y subgrupos), Codeberg, Gitea y Forgejo funcionan igual; solo repositorios públicos, sin token.
- **Detección de actualizaciones.** *Buscar actualizaciones* revisa todos los proyectos y resalta los nuevos (`Actualización disponible: v1.0 -> v1.1`). *Marcar visto* limpia un proyecto, **Marcar todos vistos** los limpia todos.
- **Categorías y pestañas.** Cada proyecto puede estar en una categoría; cada categoría se convierte en una pestaña, con el número de sus proyectos y una **insignia** roja para los que tienen novedades, como en el móvil.
- **Ordenar por sistema.** Archiva los proyectos cuyo nombre termina en un sistema, por ejemplo `Gran Turismo 7 (PS4)`, bajo *PS4*. Muestra lo que hará y pregunta antes; las categorías que elegiste tú nunca se tocan.
- **Mejores nombres.** Al añadir un proyecto de GitHub se lee el README: el nombre pasa a ser el título del README, o lo que significa una sigla (`MKW` es *Mario Kart World*). Puedes renombrar cualquier proyecto con el lápiz, **F2** o el menú del botón derecho.
- **Busca** en GitHub y GitLab por palabras (`nier recomp`) y añade un resultado con un clic.
- **Tres temas:** Claro, Oscuro y **Neon** (por defecto), con bordes luminosos y pestañas con los colores de los fabricantes de consolas.
- **Cinco idiomas: English, Italiano, Español, Português (Brasil), Français.** La aplicación arranca en el idioma de Windows; la bandera de abajo a la derecha lo cambia al instante.
- **Imágenes pequeñas** (opcionales, desactivadas por defecto): el avatar del propietario de cada proyecto junto a su nombre, descargado en tu PC al activarlo en *Ajustes* y guardado en una carpeta `thumbs` junto a `projects.json`. No se incluye nada en la aplicación.
- **Aviso de nueva versión:** como máximo una vez al día, al iniciar, la app mira la última release de este repositorio y te avisa una vez si hay una más reciente, ofreciendo abrir la página de descarga. Nunca instala nada por sí sola; se desactiva en *Ajustes*.
- **Guarda una copia del README:** clic derecho > *Guardar README e info de la release* crea una carpeta con el nombre de tu lista (en `notes`, junto a `projects.json`) con el `README.md` del proyecto y un `RELEASE.txt` con la última release y su página de descarga. No se descarga nada más.
- **Favoritos y papelera:** marca con una estrella los proyectos que te importan (pestaña propia, si quieres primeros en la lista, comprobados antes; con la pestaña Favoritos abierta la comprobación solo los incluye a ellos). *Mover a la papelera* mantiene el proyecto en la lista sin comprobarlo; los que parecen desaparecidos se mueven allí de una vez, tras tu confirmación.
- **Categorías a tu manera:** renombrar, reordenar, color y un icono para cada pestaña: por defecto un pequeño cuadro con las siglas del sistema, una forma dibujada o una imagen tuya.
- **Importar / Exportar** la lista en `.json` (combinar o reemplazar; el token nunca se exporta).
- Orden por columna, DPI por monitor, columnas redimensionables. Portátil: sin instalador ni entradas en el registro. Los datos están en `projects.json` junto al exe (o en `%APPDATA%\KZReleaseTracker` si esa carpeta es de solo lectura).

## Compilar

Necesitas [Rust](https://rustup.rs) (opción predeterminada *MSVC*) y **Build Tools for Visual Studio** con la carga de trabajo *Desarrollo de escritorio con C++* (incluye el Windows SDK).

```bat
build.bat
```

El resultado queda en `dist\`: `KZReleaseTracker.exe`, su `.sha256` y las notas de la release. A mano: `cargo test --lib` ejecuta las pruebas de la lógica y `cargo build --release` crea `target\release\kz-release-tracker.exe`. Los pasos para publicar una release están en [RELEASING.md](RELEASING.md).

## Ajustes y datos

- El token de GitHub opcional (Ajustes) se guarda en texto plano en `projects.json` y nunca se exporta. El uso normal no lo necesita: las releases se leen del feed público de GitHub. Solo se envía a `github.com`, nunca a otro host.
- Los demás hosts se leen desde su API pública. Los borradores se ignoran; solo cuentan las releases oficiales, no los tags sueltos.
- Los enlaces guardados solo se abren si apuntan al host del propio proyecto. Lo que responde un servidor se trata como no fiable. La aplicación nunca desactiva la comprobación de certificados TLS.
- `projects.json` sigue siendo compatible con las aplicaciones de las que procede: las listas pueden pasar de una a otra, y estas ignoran lo que no conocen (las categorías).

## Añadir un idioma

Cada texto visible se escribe una sola vez en inglés en el código, como `t("...")`. Los textos en italiano y español son las tablas de `src/i18n/it.rs` y `src/i18n/es.rs`: copia una, traduce la parte derecha, añade el idioma en `src/i18n.rs` y su bandera en `src/fx.rs`. La prueba `every_text_is_translated` lista lo que falte.

## Créditos

KZ Release Tracker es un fork y existe gracias al trabajo de otros:

- **[santosasarno-code](https://github.com/santosasarno-code)** escribió [**GitHub Release Tracker (edición Rust)**](https://github.com/santosasarno-code/github-release-tracker-rs), la aplicación en la que se basa esta, a su vez una reescritura de la aplicación original en Python / tkinter [**github-release-tracker**](https://github.com/santosasarno-code/github-release-tracker). La lectura de las releases, el formato de los datos, la ventana Win32 nativa y la primera versión de gran parte de lo que ves aquí son suyos. Gracias.
- Categorías, pestañas e insignias, nombres desde el README, *Ordenar por sistema*, búsqueda, el tema Neon, los idiomas y el resto los añadió **KingpinZero**.

Hecha con [Rust](https://www.rust-lang.org), [serde](https://serde.rs), [serde_json](https://github.com/serde-rs/json) y [windows-sys](https://github.com/microsoft/windows-rs). Los nombres y logotipos de consolas, juegos y empresas pertenecen a sus propietarios; la aplicación usa sus nombres como etiquetas y los colores de sus marcas para las pestañas.

## Más proyectos del mismo autor

* **[SSF2T DOS Edition Remastered](https://github.com/kingpinzero/SSF2T-DOS-Edition-Remastered)**: el olvidado *Super Street Fighter II Turbo* de PC CD-ROM de 1995, nativo en Windows
* **[Pray for Death: Dead Again](https://github.com/kingpinzero/DEADAGAIN)**: el juego de lucha de DOS de 1996, recompilado estáticamente para Windows y Linux
* **[Fightin' Spirit CD32 Remaster](https://github.com/kingpinzero/Fightin-Spirit-Perpetual-Craze)**: el juego de lucha italiano de culto de Light Shock, nativo en Windows y Linux
* **[Gekido Collection](https://github.com/kingpinzero/Gekido-Collection)**: *Gekido: Urban Fighters* (PS1) y *Gekido Advance* (GBA), recompilados, con lanzador y extras
* **[TOTO: Prism Arts Rally Collection](https://github.com/kingpinzero/TOTO)**: *Rally de Africa* y *Rally de Europe* (PS1), recompilados para Windows
* **[Dogana](https://github.com/kingpinzero/Dogana)**: una pequeña app para Windows que revisa un archivo descargado antes de abrirlo, con VirusTotal y los catálogos No-Intro y Redump

## Licencia

[MIT](LICENSE). Copyright (c) 2026 santosasarno-code; modificaciones copyright (c) 2026 KingpinZero. Si haces un fork, conserva ambos avisos.
