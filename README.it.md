<div align="center">

<img src="assets/logo.png" alt="KZ Release Tracker" width="128" height="128">

# KZ Release Tracker

**Segui l'ultima release dei progetti che ti interessano. Un solo `.exe` piccolo e portatile, senza account né token.**

[![Ultima release](https://img.shields.io/github/v/release/kingpinzero/kz-release-tracker?style=flat-square&color=19f0ff&labelColor=0b1020)](https://github.com/kingpinzero/kz-release-tracker/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/kingpinzero/kz-release-tracker/ci.yml?style=flat-square&labelColor=0b1020&label=build)](https://github.com/kingpinzero/kz-release-tracker/actions/workflows/ci.yml)
[![Licenza: MIT](https://img.shields.io/badge/licenza-MIT-ff3ddb?style=flat-square&labelColor=0b1020)](LICENSE)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-19f0ff?style=flat-square&labelColor=0b1020)
![Rust](https://img.shields.io/badge/fatto%20con-Rust-ff3ddb?style=flat-square&labelColor=0b1020)

[English](README.md) · **Italiano** · [Español](README.es.md)

<br>

<img src="docs/screenshot.png" alt="KZ Release Tracker, tema Neon" width="860">

</div>

<br>

KZ Release Tracker è una piccola app per Windows che segue l'ultima release dei progetti su **GitHub, GitLab, Codeberg, Gitea / Forgejo** e server self-hosted, e ti avvisa quando ne esce una nuova. È pensata per chi segue tanti progetti insieme (porting e recompilazioni, emulatori, strumenti) e vuole un'unica lista con le novità.

Legge soltanto le informazioni sulle release: non scarica e non installa nulla.

<p align="center"><a href="https://www.paypal.com/donate?business=9AU7V4X7P2UEN&no_recurring=0&currency_code=EUR&item_name=To+support+more+projects+and+development+costs.+Anything+helps%2C+even+a+coffee%21+Thanks+from+the+bottom+of+my+heart%21"><img src="https://www.paypalobjects.com/en_US/IT/i/btn/btn_donateCC_LG.gif" alt="Donate with PayPal"></a><br>
<i>Ti piace? Sostieni lo sviluppo di questo e dei progetti futuri con una donazione, anche solo un caffè ☕ Grazie di cuore ❤️</i></p>

## Download

Scarica `KZReleaseTracker.exe` dall'**[ultima release](https://github.com/kingpinzero/kz-release-tracker/releases/latest)** e avvialo. Non c'è niente da installare: bastano Windows 10 o 11 e una connessione a Internet.

> L'exe non è firmato digitalmente, quindi Windows SmartScreen può avvisarti la prima volta (*Ulteriori informazioni > Esegui comunque*). Per essere sicuro, confronta il suo SHA-256 con quello nelle note della release. Puoi anche [compilarlo da solo](#compilare).

## Funzioni

- **Aggiungi un progetto** incollando l'URL o `proprietario/repo`. GitLab (anche un tuo server, con gruppi e sottogruppi), Codeberg, Gitea e Forgejo funzionano allo stesso modo; solo repository pubblici, nessun token.
- **Rilevamento degli aggiornamenti.** *Controlla aggiornamenti* aggiorna tutti i progetti ed evidenzia quelli nuovi (`Aggiornamento disponibile: v1.0 -> v1.1`). *Segna visto* azzera un progetto, **Segna tutti visti** li azzera tutti.
- **Categorie e tab.** Ogni progetto può stare in una categoria; ogni categoria diventa una tab, con il numero dei suoi progetti e un **badge** rosso per quelli con novità, come sul telefono.
- **Ordina per sistema.** Archivia i progetti il cui nome finisce con un sistema, ad esempio `Gran Turismo 7 (PS4)`, sotto *PS4*. Mostra cosa farà e chiede prima; le categorie scelte da te non vengono mai toccate.
- **Nomi migliori.** Aggiungendo un progetto GitHub viene letto il README: il nome diventa il titolo del README, o ciò che significa una sigla (`MKW` è *Mario Kart World*). Puoi rinominare ogni progetto con la matita, **F2** o il menu del tasto destro.
- **Cerca** su GitHub e GitLab per parole (`nier recomp`) e aggiungi un risultato con un clic.
- **Tre temi:** Chiaro, Scuro e **Neon** (predefinito), con bordi luminosi e tab nei colori dei produttori di console.
- **Cinque lingue: English, Italiano, Español, Português (Brasil), Français.** L'app parte nella lingua di Windows; la bandiera in basso a destra la cambia subito.
- **Piccole immagini** (facoltative, spente di default): l'avatar del proprietario di ogni progetto accanto al nome, scaricato sul tuo PC quando lo attivi in *Impostazioni* e tenuto in una cartella `thumbs` accanto a `projects.json`. Nulla è incluso nell'app.
- **Avviso nuova versione:** al massimo una volta al giorno, all'avvio, l'app controlla l'ultima release di questo repository e ti avvisa una volta se ne è uscita una più recente, offrendo di aprire la pagina di download. Non installa mai nulla da sola; si spegne in *Impostazioni*.
- **Tieni una copia del README:** tasto destro > *Salva README e info release* crea una cartella col nome della tua lista (in `notes`, accanto a `projects.json`) con il `README.md` del progetto e un `RELEASE.txt` con l'ultima release e la pagina di download. Non viene scaricato altro.
- **Preferiti e Cestino:** metti la stella ai progetti che ti stanno a cuore (tab dedicato, se vuoi in cima all'elenco, controllati per primi; con il tab Preferiti aperto il controllo riguarda solo loro). *Sposta nel Cestino* tiene il progetto nell'elenco senza controllarlo; quelli il cui repository sembra sparito si spostano lì in un colpo solo, dopo la tua conferma.
- **Categorie a modo tuo:** rinomina, ordine, colore e un'icona per ogni tab: di base un piccolo riquadro con la sigla del sistema, oppure una forma disegnata, o un'immagine tua.
- **Importa / Esporta** l'elenco in `.json` (unisci o sostituisci; il token non viene mai esportato).
- Ordinamento per colonna, DPI per monitor, colonne ridimensionabili. Portatile: niente installer, niente voci nel registro. I dati sono in `projects.json` accanto all'exe (o in `%APPDATA%\KZReleaseTracker` se quella cartella è in sola lettura).

## Compilare

Servono [Rust](https://rustup.rs) (opzione predefinita *MSVC*) e **Build Tools for Visual Studio** con il carico di lavoro *Sviluppo di applicazioni desktop con C++* (include il Windows SDK).

```bat
build.bat
```

Il risultato è in `dist\`: `KZReleaseTracker.exe`, il suo `.sha256` e le note di release. A mano: `cargo test --lib` esegue i test della logica, `cargo build --release` crea `target\release\kz-release-tracker.exe`. I passi per pubblicare una release sono in [RELEASING.md](RELEASING.md).

## Impostazioni e dati

- Il token GitHub facoltativo (Impostazioni) è salvato in chiaro in `projects.json` e non viene mai esportato. L'uso normale non lo richiede: le release si leggono dal feed pubblico di GitHub. Viene inviato solo a `github.com`, mai ad altri host.
- Gli altri host si leggono dalle loro API pubbliche. Le bozze sono ignorate; contano solo le release ufficiali, non i semplici tag.
- I link salvati si aprono solo se puntano all'host del progetto. Ciò che risponde un server è trattato come non fidato. L'app non disattiva mai il controllo dei certificati TLS.
- `projects.json` resta compatibile con le app da cui deriva: gli elenchi possono passare dall'una all'altra, e loro ignorano ciò che non conoscono (le categorie).

## Aggiungere una lingua

Ogni testo visibile è scritto una sola volta in inglese nel codice, come `t("...")`. I testi italiani e spagnoli sono le tabelle in `src/i18n/it.rs` e `src/i18n/es.rs`: copiane una, traduci la parte a destra, aggiungi la lingua in `src/i18n.rs` e la sua bandiera in `src/fx.rs`. Il test `every_text_is_translated` elenca ciò che manca.

## Crediti

KZ Release Tracker è un fork e esiste grazie al lavoro di altri:

- **[santosasarno-code](https://github.com/santosasarno-code)** ha scritto [**GitHub Release Tracker (edizione Rust)**](https://github.com/santosasarno-code/github-release-tracker-rs), l'app su cui questa si basa, a sua volta una riscrittura dell'app originale Python / tkinter [**github-release-tracker**](https://github.com/santosasarno-code/github-release-tracker). La lettura delle release, il formato dei dati, la finestra Win32 nativa e la prima versione di gran parte di ciò che vedi qui sono loro. Grazie.
- Categorie, tab e badge, nomi dal README, *Ordina per sistema*, ricerca, tema Neon, lingue e il resto li ha aggiunti **KingpinZero**.

Costruita con [Rust](https://www.rust-lang.org), [serde](https://serde.rs), [serde_json](https://github.com/serde-rs/json) e [windows-sys](https://github.com/microsoft/windows-rs). Nomi e loghi di console, giochi e aziende appartengono ai rispettivi proprietari; l'app usa i loro nomi come etichette e i colori dei marchi per le tab.

## Altri progetti dello stesso autore

* **[SSF2T DOS Edition Remastered](https://github.com/kingpinzero/SSF2T-DOS-Edition-Remastered)**: il dimenticato *Super Street Fighter II Turbo* per PC CD-ROM del 1995, nativo su Windows
* **[Pray for Death: Dead Again](https://github.com/kingpinzero/DEADAGAIN)**: il picchiaduro DOS del 1996, ricompilato staticamente per Windows e Linux
* **[Fightin' Spirit CD32 Remaster](https://github.com/kingpinzero/Fightin-Spirit-Perpetual-Craze)**: il picchiaduro italiano di culto di Light Shock, nativo su Windows e Linux
* **[Gekido Collection](https://github.com/kingpinzero/Gekido-Collection)**: *Gekido: Urban Fighters* (PS1) e *Gekido Advance* (GBA), ricompilati, con launcher ed extra
* **[TOTO: Prism Arts Rally Collection](https://github.com/kingpinzero/TOTO)**: *Rally de Africa* e *Rally de Europe* (PS1), ricompilati per Windows
* **[Dogana](https://github.com/kingpinzero/Dogana)**: una piccola app per Windows che controlla un file scaricato prima di aprirlo, con VirusTotal e i cataloghi No-Intro e Redump

## Licenza

[MIT](LICENSE). Copyright (c) 2026 santosasarno-code; modifiche copyright (c) 2026 KingpinZero. Se fai un fork, mantieni entrambe le note.
