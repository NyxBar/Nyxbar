//! The webview dictionaries (`src/i18n`) at run time: the native widgets look strings up by the same keys, so a
//! wording change in the TS dictionaries reaches both docks. Each language is parsed once, when first asked for.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::Lang;

/// `"key": "value"` pairs of one TS object literal starting at `start` and ending at the first
/// line that is just `}` / `};` (values keep their TS escapes; see `unescape`).
pub(crate) fn pairs(src: &str, start: &str) -> Vec<(String, String)> {
    let from = src.find(start).unwrap_or_else(|| panic!("{start} not found")) + start.len();
    let body = &src[from..from + src[from..].find("\n}").expect("object end")];
    let mut strings = Vec::new(); // (literal, followed by ':')
    let mut chars = body.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut end = i + 1;
        while let Some((j, c)) = chars.next() {
            end = j;
            if c == '\\' {
                chars.next();
            } else if c == '"' {
                break;
            }
        }
        let colon = body[end + 1..].trim_start().starts_with(':');
        strings.push((body[i + 1..end].to_string(), colon));
    }
    let mut out = Vec::new();
    let mut it = strings.into_iter();
    while let Some((s, colon)) = it.next() {
        if colon {
            out.push((s, it.next().expect("value").0));
        }
    }
    out
}

/// The escapes of a TS string literal: `\"`, `\\`, `\n`, `\t`, `\uXXXX`, `\u{…}`.
pub(crate) fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('u') => {
                let hex: String = if it.peek() == Some(&'{') {
                    it.next();
                    it.by_ref().take_while(|&c| c != '}').collect()
                } else {
                    it.by_ref().take(4).collect()
                };
                if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(ch);
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn source(lang: Lang) -> (&'static str, &'static str) {
    const BASE: &str = include_str!("../../i18n/translations.ts");
    match lang {
        Lang::Fr => (BASE, "const fr: Dictionary = {"),
        Lang::En => (BASE, "const en = {"),
        Lang::Es => (include_str!("../../i18n/locales/es.ts"), "= {"),
        Lang::De => (include_str!("../../i18n/locales/de.ts"), "= {"),
        Lang::Tr => (include_str!("../../i18n/locales/tr.ts"), "= {"),
        Lang::Ar => (include_str!("../../i18n/locales/ar.ts"), "= {"),
        Lang::Ja => (include_str!("../../i18n/locales/ja.ts"), "= {"),
        Lang::Pt => (include_str!("../../i18n/locales/pt.ts"), "= {"),
        Lang::It => (include_str!("../../i18n/locales/it.ts"), "= {"),
        Lang::Ru => (include_str!("../../i18n/locales/ru.ts"), "= {"),
        Lang::Ko => (include_str!("../../i18n/locales/ko.ts"), "= {"),
        Lang::Zh => (include_str!("../../i18n/locales/zh.ts"), "= {"),
        Lang::Nl => (include_str!("../../i18n/locales/nl.ts"), "= {"),
        Lang::Fa => (include_str!("../../i18n/locales/fa.ts"), "= {"),
        Lang::Uk => (include_str!("../../i18n/locales/uk.ts"), "= {"),
        Lang::Pl => (include_str!("../../i18n/locales/pl.ts"), "= {"),
        Lang::He => (include_str!("../../i18n/locales/he.ts"), "= {"),
    }
}

type Dict = HashMap<&'static str, &'static str>;

/// Strings only the native dock has (no WebView page shows them yet): `(key, English, French)`. A webview dictionary
/// that has the key wins; the other languages are in `i18n/native.txt`.
pub const NATIVE: &[(&str, &str, &str)] = &[
    ("settings.appPreviewControls", "Playback buttons in previews", "Boutons de lecture dans les aperçus"),
    ("settings.appPreviewControlsHint", "Previous, play and next under the windows of an app that plays music or a video.", "Précédent, lecture et suivant sous les fenêtres d’une application qui joue de la musique ou une vidéo."),
    ("preview.actionUnavailable", "The app no longer accepts this command", "L'application n'accepte plus cette commande"),
    ("winx.control", "Control Panel", "Panneau de configuration"),
    ("desktops.move", "Move windows between desktops", "Changer une fenêtre de bureau"),
    ("settings.barText", "Bar text color", "Couleur du texte de la barre"),
    ("settings.ambianceCover", "Cover picture behind the bar", "Pochette derrière la barre"),
    ("settings.ambianceCoverHint", "With a solid theme. Off: the bar only takes the colors of the cover.", "Avec un thème uni. Désactivé : la barre prend seulement les couleurs de la pochette."),
    ("frame.zoom", "Zoom", "Zoom"),
    ("frame.moveX", "Left to right", "Gauche à droite"),
    ("frame.moveY", "Top to bottom", "Haut en bas"),
    ("settings.trackToast", "Show a notification when the song changes", "Afficher une notification quand le morceau change"),
    ("menu.pinStart", "Pin to Start menu", "Épingler au menu Démarrer"),
    ("settings.attentionStyle", "Attention effect", "Effet d'attention"),
    ("settings.attentionFlash", "Flash", "Clignotement"),
    ("settings.attentionBounce", "Bounce", "Rebond"),
    ("settings.windowGap", "Window gap", "Espacement des fenêtres"),
    ("settings.windowGapHint", "Space between the dock and maximized windows, from 0 to 48 px.", "Espace entre le dock et les fenêtres agrandies, de 0 à 48 px."),
    ("settings.hideMaximized", "Also hide over maximized windows", "Masquer aussi devant les fenêtres agrandies"),
    ("settings.adaptiveKeepStretched", "Keep adaptive bar stretched", "Garder la barre adaptative étirée"),
    (
        "settings.adaptiveKeepStretchedHint",
        "Stay stretched while any visible maximized window is on the screen, even behind smaller windows",
        "Reste étirée tant qu'une fenêtre agrandie est visible sur l'écran, même derrière une plus petite fenêtre",
    ),
    ("settings.hideIdleMedia", "Hide media widget when idle", "Masquer le widget média à l'arrêt"),
    (
        "settings.hideIdleMediaHint",
        "Collapse the media tile out of the bar when nothing is playing",
        "Retire la tuile média de la barre lorsqu'aucune lecture n'est en cours",
    ),
    ("settings.autoBalanceSearch", "Auto-balance Search bar width", "Équilibrer la largeur de la recherche"),
    (
        "settings.autoBalanceSearchHint",
        "Dynamically resize the Search tile left of the divider so both sides stay symmetrical",
        "Ajuste dynamiquement la largeur de la recherche à gauche du séparateur pour garder les deux côtés symétriques",
    ),
    ("settings.winKeyOpensSearch", "Open Search on Windows key", "Ouvrir la recherche avec la touche Win"),
    (
        "settings.winKeyOpensSearchHint",
        "Pressing the Windows key opens Search when Search is on the bar (clicking the Start icon still opens Start)",
        "La touche Windows ouvre la recherche lorsqu'elle est dans la barre (cliquer sur Démarrer ouvre toujours le menu)",
    ),
    ("menu.runAsAdmin", "Run as administrator", "Exécuter en tant qu'administrateur"),
    ("menu.endTask", "End task", "Fin de tâche"),
    ("menu.copyPath", "Copy as path", "Copier comme chemin"),
    ("menu.properties", "Properties", "Propriétés"),
    ("prayer.jakimZone", "JAKIM zone", "Zone JAKIM"),
    ("prayer.jakimZoneHint", "Official times from JAKIM e-Solat for your zone", "Horaires officiels JAKIM e-Solat de votre zone"),
    ("widget.wifi.name", "Wi-Fi", "Wi-Fi"),
    ("widget.antigravity.name", "Antigravity", "Antigravity"),
    ("account.signIn.antigravity", "Sign in with Antigravity", "Se connecter avec Antigravity"),
    (
        "account.antigravity.note",
        "Needs the Antigravity CLI (agy 1.5.22 or later). Nyxbar reads the quota through « agy usage » and never sees your sign-in.",
        "Nécessite la CLI Antigravity (agy 1.5.22 ou plus récent). Nyxbar lit le quota avec « agy usage » et ne voit jamais votre connexion.",
    ),
    ("widget.antigravity.desc", "Gemini and Claude/GPT 5-hour and weekly quota from the agy CLI", "Quotas 5 heures et hebdomadaires Gemini et Claude/GPT, lus par la CLI agy"),
    ("widget.wifi.desc", "The network in use, its signal, and the network list", "Le réseau utilisé, son signal et la liste des réseaux"),
    ("net.notConnected", "Not connected", "Non connecté"),
    ("net.connectedShort", "Connected", "Connecté"),
    ("settings.thanks", "Thanks to everyone who reported bugs", "Merci à tous ceux qui ont signalé des bugs"),
    ("menu.unpinStart", "Unpin from Start menu", "Détacher du menu Démarrer"),
    ("menu.pinBoth", "Pin to dock and Start menu", "Épingler au dock et au menu Démarrer"),
    ("menu.startPicture", "Image or GIF…", "Image ou GIF…"),
    ("menu.startPictureReset", "Back to the Nyxbar mark", "Revenir au logo Nyxbar"),
    ("menu.floatPicture", "Float on screen", "Faire flotter sur l'écran"),
    ("menu.unfloat", "Close floating picture", "Fermer l'image flottante"),
    ("menu.framePicture", "Choose a picture or GIF…", "Choisir une image ou un GIF…"),
    ("menu.floatNew", "Float a picture on screen…", "Faire flotter une image…"),
    ("settings.alwaysOnTop", "Always on top", "Toujours au premier plan"),
    ("settings.desktopOnly", "Only on the desktop", "Seulement sur le bureau"),
    (
        "settings.desktopOnlyHint",
        "The bar shows only while the desktop and your wallpaper are in front. Any open app slides it away; the screen edge brings it back",
        "La barre ne s'affiche que lorsque le bureau est au premier plan, avec votre fond d'écran. Toute application ouverte la masque, le bord de l'écran la rappelle",
    ),
    ("settings.dockExtraHeight", "Extra dock height", "Hauteur supplémentaire du dock"),
    ("settings.gpu", "GPU", "GPU"),
    ("settings.gpuHint", "Which processor draws the bar and its animations. The docks rebuild on it as soon as you pick another one.", "Quel processeur dessine la barre et ses animations. Les docks se reconstruisent dessus dès que vous en choisissez un autre"),
    ("settings.gpuMode", "Processor", "Processeur"),
    ("settings.gpuActive", "In use", "Utilisée"),
    ("settings.gpuAuto", "Automatic", "Automatique"),
    ("settings.gpuIntegrated", "Integrated (iGPU)", "Intégrée (iGPU)"),
    ("settings.gpuDiscrete", "Discrete (dGPU)", "Dédiée (dGPU)"),
    ("settings.barAdaptive", "Adaptive", "Adaptative"),
    (
        "settings.barStyleHintAdaptive",
        "Adaptive: a floating capsule over the desktop that stretches along the whole edge while an app is maximized.",
        "Adaptative : une capsule flottante sur le bureau, qui s'étire sur tout le bord quand une application est agrandie.",
    ),
    ("settings.autoHideStyle", "Hide animation", "Animation de masquage"),
    ("settings.autoHideSlide", "Slide", "Glissement"),
    ("settings.autoHideFade", "Fade", "Fondu"),
    ("settings.autoHideScale", "Modern", "Moderne"),
    ("settings.dragHint", "You can also drag the bar itself up or down: it stays where you drop it, and snaps to the top past the middle of the screen.", "Vous pouvez aussi faire glisser la barre vers le haut ou le bas : elle reste où vous la lâchez, et passe en haut au-delà du milieu de l'écran."),
    ("flyout.wifiNetworks", "Wi-Fi networks", "Réseaux Wi-Fi"),
    ("flyout.bluetoothDevices", "Bluetooth devices", "Appareils Bluetooth"),
    ("flyout.openSettings", "More settings", "Plus de paramètres"),
    ("settings.lyricsPlacement", "Lyrics position", "Position des paroles"),
    ("settings.lyricsInDock", "Under the song title", "Sous le titre"),
    ("settings.lyricsOutside", "Outside the dock", "À côté du dock"),
    ("settings.showLyrics", "Show lyrics", "Afficher les paroles"),
    ("settings.showLyricsHint", "The floating player shows the current line of the song. Sends the artist and title to lrclib.net.", "Le lecteur flottant affiche la ligne en cours de la chanson. Envoie l'artiste et le titre à lrclib.net."),
    ("settings.keepOtherScreens", "Keep the bar on the other screens", "Garder la barre sur les autres écrans"),
    ("settings.keepOtherScreensHint", "A game or fullscreen app hides the bar only on its own screen, even while you use another one. Rest the cursor on the screen edge to open it there.", "Un jeu ou une application en plein écran masque la barre seulement sur son écran, même quand vous en utilisez un autre. Laissez le curseur au bord de l'écran pour l'y ouvrir."),
    ("settings.font", "Font", "Police"),
    ("settings.lockWidgets", "Lock widgets", "Verrouiller les widgets"),
    ("settings.unlockWidgets", "Unlock widgets", "Déverrouiller les widgets"),
    ("widget.desk-widgets.name", "Desktop widgets", "Widgets du bureau"),
    ("widget.desk-widgets.desc", "Large weather, calendar, clock and photo cards on your desktop, under every app", "De grandes cartes météo, calendrier, horloge et photo sur le bureau, sous toutes les apps"),
    ("desk.title", "Desktop widgets", "Widgets du bureau"),
    ("desk.hint", "On your desktop, under every app", "Sur le bureau, sous toutes les apps"),
    ("settings.dateFormat", "Date", "Date"),
    ("settings.dateFormatHint", "The order of day, month and year on the clock. Automatic follows the language.", "L'ordre du jour, du mois et de l'année sur l'horloge. Automatique suit la langue."),
    ("startbtn.windows", "Use Windows logo", "Utiliser le logo Windows"),
    ("settings.lockBarSize", "Lock the bar size", "Verrouiller la taille de la barre"),
    ("settings.lockBarSizeHint", "Dragging the ends or the edge of the bar no longer resizes it. The size slider still works.", "Tirer les bouts ou le bord de la barre ne la redimensionne plus. Le curseur de taille fonctionne toujours."),
    ("settings.lockWidgetsHint", "Widgets on the bar can no longer be moved, resized or removed by accident.", "Les widgets de la barre ne peuvent plus être déplacés, redimensionnés ou retirés par erreur."),
    ("settings.oldThemes", "Old themes", "Anciens thèmes"),
    ("settings.legacy", "Legacy mode", "Mode Legacy"),
    ("settings.legacyHint", "The original Nyxbar look: Segoe UI, clear liquid glass, the bulge. Off puts your look back.", "Le look de Nyxbar d'origine : Segoe UI, verre liquide clair, la bulle. Désactivé, votre look revient."),
    ("settings.oldThemesHint", "The brighter colors and Start button from before Nyxbar.", "Les couleurs plus vives et le bouton Démarrer d'avant Nyxbar."),
    ("settings.dwellReveal", "Come back as soon as the cursor touches the edge", "Revenir dès que le curseur touche le bord"),
    ("settings.music", "Music", "Musique"),
    ("settings.soundWave", "Bubble that beats with the music", "Bulle qui bat avec la musique"),
    ("settings.perMonitorMedia", "Media effects on active monitor only", "Effets média sur l'écran actif uniquement"),
    ("settings.perMonitorMediaHint", "Only pulses the bar and music ambiance on the screen where the media window is.", "N'anime la bulle et l'ambiance musicale que sur l'écran de la fenêtre média."),
    ("settings.adaptiveSplitStretch", "Keep stretched in split-screen", "Rester étirée en écran partagé"),
    ("settings.adaptiveSplitStretchHint", "Keeps the adaptive bar stretched when snapped windows fill the screen.", "Garde la barre adaptative étirée lorsque des fenêtres ancrées remplissent l'écran."),
    ("settings.dynamicNotch", "Dynamic notch", "Encoche dynamique"),
    ("settings.dynamicNotchHint", "A black notch at the top centre of the screen that grows under the cursor. Drag any widget there to put it in the notch.", "Une encoche noire en haut au centre de l'écran, qui s'agrandit sous le curseur. Glissez n'importe quel widget à cet endroit pour le mettre dedans."),
    ("settings.musicBulge", "Bubble strength", "Intensité de la bulle"),
    ("settings.accentControls", "Media buttons in the accent color", "Boutons média en couleur d'accent"),
    ("settings.volumeStep", "Volume step of the mouse wheel", "Pas du volume à la molette"),
    ("settings.gamePerformance", "In-game performance", "Performances en jeu"),
    ("settings.gameMode", "Game mode", "Mode jeu"),
    ("settings.quickToggles", "Quick toggles", "Interrupteurs rapides"),
    ("settings.toggleHotspot", "Mobile hotspot", "Point d'accès mobile"),
    ("settings.toggleFocus", "Focus (Nyxbar)", "Concentration (Nyxbar)"),
    ("settings.toggleMic", "Microphone", "Micro"),
    ("settings.toggleSaver", "Energy saver", "Économiseur d'énergie"),
    ("settings.toggleDark", "Windows dark mode", "Mode sombre de Windows"),
    ("battery.saver", "Battery saver", "Économiseur de batterie"),
    ("battery.saverHint", "Applies while the PC runs on battery", "S'applique quand le PC est sur batterie"),
    ("battery.settings", "Power settings", "Paramètres d'énergie"),
    ("picker.categoryOff", "The widgets of this category are turned off in Settings › Modules.", "Les widgets de cette catégorie sont désactivés dans Paramètres › Modules."),
    ("tray.appMenu", "App menu", "Menu de l'application"),
    ("tray.dropPin", "Release to pin", "Relâchez pour épingler"),
    ("tray.dropCancel", "Release to cancel", "Relâchez pour annuler"),
    ("tray.dragToPin", "Drag to the bar to pin", "Glissez vers la barre pour épingler"),
    ("tray.pin", "Keep on the bar", "Garder sur la barre"),
    ("tray.unpin", "Remove from the bar", "Retirer de la barre"),
    ("settings.altTabHover", "Select a window by moving the mouse over it", "Sélectionner une fenêtre au survol de la souris"),
    ("settings.adminKeys", "Work over administrator apps", "Fonctionner par-dessus les applications administrateur"),
    ("settings.adminKeysHint", "Alt+Tab and the Windows key keep opening Nyxbar while an app run as administrator is in front. Windows asks for permission once: a small helper is added to Program Files.", "Alt+Tab et la touche Windows continuent d'ouvrir Nyxbar quand une application lancée en administrateur est devant. Windows demande l'autorisation une fois : un petit assistant est ajouté dans Program Files."),
    ("settings.adminKeysFailed", "Permission was not given: nothing was changed", "Autorisation refusée : rien n'a été modifié"),
    ("settings.adminKeysOld", "The key helper is out of date", "L'assistant clavier n'est plus à jour"),
    ("settings.adminKeysUpdate", "Update", "Mettre à jour"),
    ("devices.noLevel", "Doesn't share its battery level", "Ne communique pas sa batterie"),
    ("devices.emptyHint", "No connected device found. Bluetooth devices, Logitech wireless devices and Xbox controllers appear here once they are on.", "Aucun appareil connecté. Les appareils Bluetooth, les périphériques sans fil Logitech et les manettes Xbox apparaissent ici une fois allumés."),
    ("devices.settings", "Bluetooth settings", "Paramètres Bluetooth"),
    ("widget.notifications.name", "Notifications", "Notifications"),
    ("widget.notifications.desc", "Windows' notification center: read, open or clear what apps sent you", "Le centre de notifications de Windows : lire, ouvrir ou effacer ce que les applications ont envoyé"),
    ("notifications.none", "No new notifications", "Aucune nouvelle notification"),
    ("notifications.clearAll", "Clear all", "Tout effacer"),
    ("notifications.off", "Access is off", "Accès désactivé"),
    ("notifications.offHint", "Windows does not let apps read your notifications yet. In Windows settings, turn on notification access for this device, for apps, and for desktop apps. They stay on this PC.", "Windows ne laisse pas encore les applications lire vos notifications. Dans les paramètres Windows, activez l'accès aux notifications pour cet appareil, pour les applications et pour les applications de bureau. Elles restent sur ce PC."),
    ("notifications.allow", "Open Windows settings", "Ouvrir les paramètres Windows"),
    ("settings.taskbarRestore", "Show the Windows taskbar", "Afficher la barre des tâches Windows"),
    ("settings.iconMagnify", "Icons grow on hover", "Les icônes grossissent au survol"),
    ("settings.iconMagnifyHint", "Off: the icons stay in place under the cursor, the bubble effect still follows it.", "Désactivé : les icônes restent en place sous le curseur, l'effet de bulle le suit toujours."),
    ("settings.dimMinimized", "Dim minimized apps", "Atténuer les applications réduites"),
    ("settings.dimMinimizedHint", "An app whose windows are all minimized shows a fainter icon.", "Une application dont toutes les fenêtres sont réduites affiche une icône plus pâle."),
    ("settings.minimizedOpacity", "Visibility of minimized apps", "Visibilité des applications réduites"),
    ("widget.folder.name", "App Folder", "Dossier d'applications"),
    ("widget.folder.desc", "Group apps in one tile, with your own picture or GIF", "Regroupe des apps dans une tuile, avec votre image ou GIF"),
    ("widget.control-center.name", "Control Center", "Centre de contrôle"),
    ("widget.control-center.desc", "Wi-Fi, Bluetooth, sound, brightness, music, timer and power in one panel", "Wi-Fi, Bluetooth, son, luminosité, musique, minuteur et alimentation dans un seul panneau"),
    ("widget.timer.name", "Timer", "Minuteur"),
    ("widget.timer.desc", "Pick 1 to 60 minutes, the countdown stays on the bar", "Choisissez 1 à 60 minutes, le compte à rebours reste sur la barre"),
    ("widget.power.name", "Power", "Alimentation"),
    ("widget.power.desc", "Battery, Windows power mode and keeping the screen on", "Batterie, mode d'alimentation de Windows et écran toujours allumé"),
    ("widget.trash.name", "Recycle Bin", "Corbeille"),
    ("widget.trash.desc", "What is in the Recycle Bin: open it or empty it", "Le contenu de la corbeille : l'ouvrir ou la vider"),
    ("widget.pulse.name", "PC Pulse", "Pouls du PC"),
    ("widget.pulse.desc", "A heart that beats faster the busier your PC is", "Un cœur qui bat plus vite quand le PC travaille"),
    ("widget.day-progress.name", "Day Progress", "Progression du jour"),
    ("widget.day-progress.desc", "Today's hours, filling up one by one", "Les heures du jour qui se remplissent"),
    ("widget.month-progress.name", "Month Progress", "Progression du mois"),
    ("widget.month-progress.desc", "A dot for every day of the month", "Un point par jour du mois"),
    ("widget.year-progress.name", "Year Progress", "Progression de l'année"),
    ("widget.year-progress.desc", "How much of the year is gone, and every day of it", "La part de l'année écoulée, jour par jour"),
    ("widget.flip-clock.name", "Flip Clock", "Horloge à volets"),
    ("widget.flip-clock.desc", "Cards that turn over every minute", "Des cartes qui tournent chaque minute"),
    ("widget.segment-clock.name", "Segment Clock", "Horloge à segments"),
    ("widget.segment-clock.desc", "The time in glowing segments, with the date", "L'heure en segments lumineux, avec la date"),
    ("widget.analog-clock.name", "Analog Clock", "Horloge à aiguilles"),
    ("widget.analog-clock.desc", "A dial with two hands", "Un cadran et deux aiguilles"),
    ("widget.date.name", "Date", "Date"),
    ("widget.date.desc", "The weekday and the date, large", "Le jour et la date, en grand"),
    ("widget.day-number.name", "Calendar Page", "Page de calendrier"),
    ("widget.day-number.desc", "Today's number on a calendar page", "Le jour sur une page de calendrier"),
    ("widget.week.name", "Week", "Semaine"),
    ("widget.week.desc", "The seven days of this week", "Les sept jours de la semaine"),
    ("widget.world-time.name", "City Time", "Heure d'une ville"),
    ("widget.world-time.desc", "One more city in big digits", "Une autre ville en grands chiffres"),
    ("widget.clock-weather.name", "Three Blocks", "Trois blocs"),
    ("widget.clock-weather.desc", "Time, date and temperature side by side", "L'heure, la date et la température côte à côte"),
    ("widget.weather-hours.name", "Hourly Weather", "Météo par heure"),
    ("widget.weather-hours.desc", "The next hours, one by one", "Les prochaines heures, une à une"),
    ("widget.weather-details.name", "Rain & Wind", "Pluie et vent"),
    ("widget.weather-details.desc", "The chance of rain, the wind and the day's range", "Risque de pluie, vent et écart du jour"),
    ("widget.battery-ring.name", "Battery Ring", "Batterie en anneau"),
    ("widget.battery-ring.desc", "The charge as a ring around its number", "La charge en anneau autour du nombre"),
    ("widget.battery-cells.name", "Battery Cells", "Batterie à cellules"),
    ("widget.battery-cells.desc", "Twelve cells that light with the charge", "Douze cellules qui s'allument avec la charge"),
    ("widget.battery-gauge.name", "Battery Dial", "Cadran de batterie"),
    ("widget.battery-gauge.desc", "A needle between empty and full", "Une aiguille entre vide et plein"),
    ("widget.battery-dots.name", "Battery Dots", "Batterie en points"),
    ("widget.battery-dots.desc", "The charge as a field of dots", "La charge en champ de points"),
    ("widget.ai-limits.name", "AI Limits", "Limites IA"),
    ("widget.ai-limits.desc", "Your two fullest AI plans on one tile", "Vos deux forfaits IA les plus remplis"),
    ("widget.revenue-total.name", "Total Revenue", "Revenu total"),
    ("widget.revenue-total.desc", "Stripe, Polar and Dodo added up", "Stripe, Polar et Dodo additionnés"),
    ("widget.theme.name", "Windows Theme", "Thème de Windows"),
    ("widget.theme.desc", "Dark or light Windows in one click", "Windows sombre ou clair en un clic"),
    ("widget.show-desktop.name", "Show Desktop", "Afficher le bureau"),
    ("widget.show-desktop.desc", "Hides every window, and brings them back", "Masque toutes les fenêtres, puis les ramène"),
    ("widget.touch-keyboard.name", "On-Screen Keyboard", "Clavier visuel"),
    ("widget.touch-keyboard.desc", "Windows' keyboard on the screen", "Le clavier de Windows à l'écran"),
    ("widget.focus.name", "Do Not Disturb", "Ne pas déranger"),
    ("widget.focus.desc", "Silences Nyxbar' notifications", "Coupe les notifications de Nyxbar"),
    ("widget.screenshot.name", "Screenshot", "Capture d'écran"),
    ("widget.screenshot.desc", "Pick an area of the screen and copy it", "Choisissez une zone de l'écran à copier"),
    ("widget.wallpaper.name", "Wallpaper", "Fond d'écran"),
    ("widget.wallpaper.desc", "The live wallpaper in use; a click puts the next", "Le fond animé en place ; un clic met le suivant"),
    ("widget.shopify.name", "Shopify", "Shopify"),
    ("widget.shopify.desc", "30-day orders total, goal ring and sparkline", "30-day orders total, goal ring and sparkline"),
    ("widget.lemonsqueezy.name", "Lemon Squeezy", "Lemon Squeezy"),
    ("widget.lemonsqueezy.desc", "30-day paid orders and trend", "30-day paid orders and trend"),
    ("widget.paddle.name", "Paddle", "Paddle"),
    ("widget.paddle.desc", "30-day completed transactions and trend", "30-day completed transactions and trend"),
    ("widget.gumroad.name", "Gumroad", "Gumroad"),
    ("widget.gumroad.desc", "30-day sales and trend", "30-day sales and trend"),
    ("widget.revenue-chart.name", "Revenue Chart", "Revenue Chart"),
    ("widget.revenue-chart.desc", "Every store's last 30 days as bars", "Every store's last 30 days as bars"),
    ("widget.plausible.name", "Plausible", "Plausible"),
    ("widget.plausible.desc", "Visitors over 30 days and today", "Visitors over 30 days and today"),
    ("widget.dub.name", "Dub", "Dub"),
    ("widget.dub.desc", "Link clicks over 30 days and today", "Link clicks over 30 days and today"),
    ("widget.resend.name", "Resend", "Resend"),
    ("widget.resend.desc", "Emails sent, today's count", "Emails sent, today's count"),
    ("widget.linear.name", "Linear", "Linear"),
    ("widget.linear.desc", "Your open issues and today's change", "Your open issues and today's change"),
    ("widget.supabase.name", "Supabase", "Supabase"),
    ("widget.supabase.desc", "Projects up and any that are not", "Projects up and any that are not"),
    ("widget.cursor.name", "Cursor", "Cursor"),
    ("widget.cursor.desc", "Monthly premium request usage", "Monthly premium request usage"),
    ("widget.stocks.name", "Stock Watchlist", "Stock Watchlist"),
    ("widget.stocks.desc", "Your tickers' prices, change and the day's line", "Your tickers' prices, change and the day's line"),
    ("widget.commands.name", "Commands", "Commands"),
    ("widget.commands.desc", "Task Manager, Terminal, Lock, Snip and more in one click", "Task Manager, Terminal, Lock, Snip and more in one click"),
    ("widget.audio-output.name", "Audio Output", "Audio Output"),
    ("widget.audio-output.desc", "The speaker in use; a click moves sound to the next", "The speaker in use; a click moves sound to the next"),
    ("widget.downloads.name", "Downloads", "Downloads"),
    ("widget.downloads.desc", "Newest downloads, one click to open", "Newest downloads, one click to open"),
    ("widget.screenshots.name", "Screenshots", "Screenshots"),
    ("widget.screenshots.desc", "Newest screenshots, one click to open", "Newest screenshots, one click to open"),
    ("widget.crypto.name", "Crypto", "Crypto"),
    ("widget.crypto.desc", "A coin's price, its change and the day's line", "Le cours d'une monnaie et sa journée"),
    ("widget.currency.name", "Currency", "Devises"),
    ("widget.currency.desc", "Today's rate and a small converter", "Le cours du jour et un petit convertisseur"),
    ("widget.chats.name", "Chats", "Discussions"),
    ("widget.chats.desc", "Unread messages of every messenger together", "Les messages non lus de toutes vos messageries"),
    ("widget.media-mini.name", "Mini Player", "Mini-lecteur"),
    ("widget.media-mini.desc", "A round play button with the track's progress", "Un bouton rond avec l'avancée du titre"),
    ("settings.launcher", "Launcher", "Lanceur"),
    ("settings.keywordsPlaceholder", "renewal, subscription", "renouvellement, abonnement"),
];

/// Values are leaked: a dictionary lives for the whole process (one per language used, about 100 KB).
fn dictionary(lang: Lang) -> &'static Dict {
    static DICTS: [OnceLock<Dict>; 17] = [const { OnceLock::new() }; 17];
    DICTS[lang as usize].get_or_init(|| {
        let (src, start) = source(lang);
        let mut d: Dict = pairs(src, start).into_iter().map(|(k, v)| (&*Box::leak(k.into_boxed_str()), &*Box::leak(unescape(&v).into_boxed_str()))).collect();
        for &(k, en, fr) in NATIVE {
            match lang {
                Lang::Fr => d.entry(k).or_insert(fr),
                Lang::En => d.entry(k).or_insert(en),
                _ => d.entry(k).or_insert_with(|| bi(lang, fr, en)),
            };
        }
        d
    })
}

/// A native string written in the code in French and English, in `lang`: `i18n/native.txt` has the other languages, one
/// line per English text (English while a line is missing).
pub fn bi(lang: Lang, fr: &'static str, en: &'static str) -> &'static str {
    static TABLE: OnceLock<HashMap<&str, Vec<&str>>> = OnceLock::new();
    const COLUMNS: [Lang; 15] = [Lang::Es, Lang::De, Lang::Tr, Lang::Ar, Lang::Ja, Lang::Pt, Lang::It, Lang::Ru, Lang::Ko, Lang::Zh, Lang::Nl, Lang::Fa, Lang::Uk, Lang::Pl, Lang::He];
    let Some(col) = COLUMNS.iter().position(|&l| l == lang) else { return if lang == Lang::Fr { fr } else { en } };
    let table = TABLE.get_or_init(|| NATIVE_TABLE.lines().skip(1).map(|l| l.split('|')).filter_map(|mut f| Some((f.next()?, f.collect()))).collect());
    table.get(en).and_then(|row| row.get(col)).copied().unwrap_or(en)
}

const NATIVE_TABLE: &str = include_str!("../../i18n/native.txt");

/// The webview string `key` in `lang`; English when it is missing there, the key itself when nowhere.
pub fn ui(lang: Lang, key: &'static str) -> &'static str {
    dictionary(lang).get(key).or_else(|| dictionary(Lang::En).get(key)).copied().unwrap_or(key)
}

/// A key built at run time (`td` in the WebView: `tier.${key}`): None when no dictionary has it.
pub fn ui_dyn(lang: Lang, key: &str) -> Option<&'static str> {
    dictionary(lang).get(key).or_else(|| dictionary(Lang::En).get(key)).copied()
}

/// `ui` with its `{name}` placeholders filled.
pub fn ui_fill(lang: Lang, key: &'static str, args: &[(&str, &str)]) -> String {
    let mut s = ui(lang, key).to_string();
    for (name, value) in args {
        s = s.replace(&format!("{{{name}}}"), value);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_strings_are_in_every_language() {
        let braces = |s: &str| s.matches('{').count();
        let mut seen = std::collections::HashSet::new();
        for line in NATIVE_TABLE.lines() {
            let row: Vec<&str> = line.split('|').collect();
            assert!(row.len() == 16 && row.iter().all(|c| !c.trim().is_empty() && braces(c) == braces(row[0])), "{line}");
            assert!(seen.insert(row[0]), "twice: {}", row[0]);
        }
        for (key, en, _) in NATIVE {
            assert!(seen.contains(en), "{key} is not in native.txt");
        }
        assert_eq!((bi(Lang::De, "Musique", "Music"), bi(Lang::Nl, "Musique", "Music"), bi(Lang::Fr, "Musique", "Music")), ("Musik", "Muziek", "Musique"));
    }

    #[test]
    fn runtime_lookup_reads_the_webview_dictionaries() {
        assert_eq!(ui(Lang::En, "volume.title"), "Volume");
        assert_eq!(ui(Lang::Fr, "volume.mute"), "Couper le son");
        assert!(!ui(Lang::Ar, "volume.output").is_ascii());
        assert_eq!(ui(Lang::En, "no.such.key"), "no.such.key");
        assert_eq!(unescape(r#"a\"b\\cé\u{1F600}\n"#), "a\"b\\cé😀\n");
        let filled = ui_fill(Lang::En, "storage.freeOf", &[("free", "12 GB"), ("total", "1 TB")]);
        assert!(filled.contains("12 GB") && filled.contains("1 TB") && !filled.contains('{'), "{filled}");
    }
}
