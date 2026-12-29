/* OmaControl — landing quick controls: account, language (10 languages), theme (23 themes).
   Shared state keys: oc demo state (omacontrol.blood.v1) for account + theme,
   omacontrol.site.lang for the site language. */
(function () {
  "use strict";

  var path = location.pathname || "";
  if (path.indexOf("/app/") === 0) return;

  var DEMO_KEY = "omacontrol.blood.v1";
  var LANG_KEY = "omacontrol.site.lang";

  var THEMES = [
    { id: "ristretto", name: "Ristretto", bg: "#2c2525", accent: "#f38d70" },
    { id: "catppuccin", name: "Catppuccin", bg: "#1e1e2e", accent: "#89b4fa" },
    { id: "catppuccin-latte", name: "Catppuccin Latte", bg: "#eff1f5", accent: "#1e66f5" },
    { id: "ethereal", name: "Ethereal", bg: "#060b1e", accent: "#7d82d9" },
    { id: "everforest", name: "Everforest", bg: "#2d353b", accent: "#7fbbb3" },
    { id: "flexoki-light", name: "Flexoki Light", bg: "#fffcf0", accent: "#205ea6" },
    { id: "gruvbox", name: "Gruvbox", bg: "#282828", accent: "#7daea3" },
    { id: "hackerman", name: "Hackerman", bg: "#0b0c16", accent: "#82fb9c" },
    { id: "jade-horse", name: "Jade Horse", bg: "#142620", accent: "#8bcbb1" },
    { id: "kanagawa", name: "Kanagawa", bg: "#1f1f28", accent: "#7e9cd8" },
    { id: "last-horizon", name: "Last Horizon", bg: "#0c0b0c", accent: "#b59790" },
    { id: "lumon", name: "Lumon", bg: "#16242d", accent: "#8bc9eb" },
    { id: "lupine", name: "Lupine", bg: "#fafafa", accent: "#3264eb" },
    { id: "matte-black", name: "Matte Black", bg: "#121212", accent: "#e68e0d" },
    { id: "miasma", name: "Miasma", bg: "#222222", accent: "#78824b" },
    { id: "nord", name: "Nord", bg: "#2e3440", accent: "#81a1c1" },
    { id: "retro-82", name: "Retro 82", bg: "#05182e", accent: "#faa968" },
    { id: "rose-pine", name: "Rose Pine", bg: "#faf4ed", accent: "#56949f" },
    { id: "solitude", name: "Solitude", bg: "#101315", accent: "#798186" },
    { id: "starship", name: "Starship", bg: "#1c1c1e", accent: "#ff9f0a" },
    { id: "tokyo-night", name: "Tokyo Night", bg: "#1a1b26", accent: "#7aa2f7" },
    { id: "vantablack", name: "Vantablack", bg: "#000000", accent: "#8d8d8d" },
    { id: "white", name: "White", bg: "#ffffff", accent: "#6e6e6e" }
  ];

  var LANGS = [
    { code: "en", name: "English", tag: "en" },
    { code: "de", name: "Deutsch", tag: "de" },
    { code: "es", name: "Español", tag: "es" },
    { code: "fr", name: "Français", tag: "fr" },
    { code: "hi", name: "हिन्दी", tag: "hi" },
    { code: "it", name: "Italiano", tag: "it" },
    { code: "ja", name: "日本語", tag: "ja" },
    { code: "pt", name: "Português", tag: "pt" },
    { code: "ru", name: "Русский", tag: "ru" },
    { code: "tr", name: "Türkçe", tag: "tr" },
    { code: "zh", name: "简体中文", tag: "zh-CN" }
  ];

  /* English source strings, keyed by short id. */
  var SRC = {
    title: "OmaControl — One remote for your TVs, ACs and Omarchy laptop",
    skip: "Skip to content",
    home: "Home",
    pricing: "Pricing",
    download: "Download",
    support: "Support",
    open_demo: "Open demo app",
    q_region: "Display settings and account",
    q_theme: "Theme",
    q_language: "Language",
    q_account: "Account",
    q_signin: "Sign in",
    q_signout: "Sign out",
    q_account_link: "Account & license",
    q_theme_title: "Choose a theme",
    q_lang_title: "Choose a language",
    q_theme_aria: "Change theme",
    q_lang_aria: "Change language",
    q_account_aria: "Account menu",
    eyebrow: "One remote · Every device",
    h1a: "All your remotes.",
    h1b: "One calm app.",
    lede: "OmaControl turns your phone into a remote for your TVs, air conditioners and your Omarchy laptop. Over Wi-Fi or IR, in Omarchy's look and feel.",
    get_app: "Get OmaControl",
    fact1: "30 days free, no card",
    fact2: "No ads on paid plans",
    fact3: "Android · iOS · Linux",
    show_eyebrow: "On your phone",
    show_h2: "This is the app.",
    show_p: "Real screens from OmaControl: your network, the remote and the AC. One thumb, every device. Scroll to move the scene.",
    feat_h2: "Three remotes become one",
    feat_p: "TVs on your Wi-Fi. Air conditioners on IR. Your Omarchy laptop too. OmaControl finds them and keeps them all in one quiet place.",
    f1t: "TVs over Wi-Fi",
    f1d: "Samsung, LG, Roku and Android TV or Google TV. Pair once, then get arrows, volume, channels, typing and voice search.",
    f2t: "Air conditioners over IR",
    f2d: "Phones with an IR blaster get 10 AC protocols, a brand wizard, Flipper-IRDB search and pasted IR codes.",
    f3t: "Your Omarchy laptop",
    f3d: "Pair it and your phone becomes its screen, trackpad, keyboard, speaker and microphone.",
    f4t: "23 Omarchy themes",
    f4d: "Ristretto is the default. Tokyo Night, Gruvbox, Rose Pine and 19 more are here. On Linux, OmaControl can follow your live theme.",
    f5t: "Ten languages",
    f5d: "Use OmaControl in the language you think in, from the first screen to the last.",
    f6t: "Stays on your network",
    f6d: "Pressing volume should not go through a cloud. Your remote talks to your devices on your own network.",
    band: "Wears every theme",
    band_more: "+ 18 more",
    how_h2: "Up and running in a minute",
    how_p: "Install, add a device, press things. That is the whole setup.",
    step1: "Step 01",
    s1t: "Install OmaControl",
    s1d: "Grab the build for Android, Linux or iOS. Every feature is open for 30 days, with no card and no ads.",
    step2: "Step 02",
    s2t: "Add a device",
    s2d: "OmaControl scans your network for TVs and laptops. Add air conditioners with an IR blaster or a pasted code.",
    step3: "Step 03",
    s3t: "Take control",
    s3d: "When the trial ends, own it forever for €24 once, or pay it off from €2 a month. No ads, ever.",
    cta_h2: "Try it free for 30 days.",
    cta_p: "Then own it for €24, or pay it off from €2 a month until it is yours. Paid plans have no ads. Free plans after the trial keep working, with ads.",
    see_pricing: "See pricing",
    legal: "Legal",
    footer_tag: "One remote for your TVs, air conditioners and Omarchy laptop. Over Wi-Fi or IR.",
    footer_legal: "OmaControl is an independent app with Omarchy's look & feel. Not affiliated with the Omarchy project.",
    footer_theme: "Default theme: Ristretto"
  };

  /* Translations: each language maps every id in SRC to its text. */
  var I18N = {
    de: {
      title: "OmaControl — Eine Fernbedienung für TVs, Klimaanlagen und dein Omarchy-Notebook",
      skip: "Zum Inhalt springen", home: "Start", pricing: "Preise", download: "Download", support: "Support", open_demo: "Demo-App öffnen",
      q_region: "Anzeige-Einstellungen und Konto", q_theme: "Design", q_language: "Sprache", q_account: "Konto", q_signin: "Anmelden", q_signout: "Abmelden",
      q_account_link: "Konto & Lizenz", q_theme_title: "Design wählen", q_lang_title: "Sprache wählen", q_theme_aria: "Design ändern", q_lang_aria: "Sprache ändern", q_account_aria: "Kontomenü",
      eyebrow: "Eine Fernbedienung · Jedes Gerät", h1a: "Alle deine Fernbedienungen.", h1b: "Eine ruhige App.",
      lede: "OmaControl macht dein Handy zur Fernbedienung für deine TVs, Klimaanlagen und dein Omarchy-Notebook. Über Wi-Fi oder IR, im Look & Feel von Omarchy.",
      get_app: "OmaControl holen", fact1: "30 Tage kostenlos, keine Karte", fact2: "Keine Werbung in bezahlten Tarifen", fact3: "Android · iOS · Linux",
      show_eyebrow: "Auf deinem Handy", show_h2: "Das ist die App.",
      show_p: "Echte Ansichten aus OmaControl: dein Netzwerk, die Fernbedienung und die Klimaanlage. Ein Daumen, jedes Gerät. Scrolle, um die Szene zu bewegen.",
      feat_h2: "Drei Fernbedienungen werden eine",
      feat_p: "TVs per Wi-Fi. Klimaanlagen per IR. Dein Omarchy-Notebook auch. OmaControl findet sie und hält alle an einem ruhigen Ort.",
      f1t: "TVs über Wi-Fi", f1d: "Samsung, LG, Roku und Android TV oder Google TV. Einmal koppeln, dann gibt es Pfeile, Lautstärke, Sender, Tippen und Sprachsuche.",
      f2t: "Klimaanlagen über IR", f2d: "Handys mit IR-Sender bekommen 10 Klima-Protokolle, einen Marken-Assistenten, Flipper-IRDB-Suche und eingefügte IR-Codes.",
      f3t: "Dein Omarchy-Notebook", f3d: "Kopple es, und dein Handy wird zu Bildschirm, Touchpad, Tastatur, Lautsprecher und Mikrofon.",
      f4t: "23 Omarchy-Designs", f4d: "Ristretto ist die Voreinstellung. Tokyo Night, Gruvbox, Rose Pine und 19 weitere sind da. Unter Linux folgt OmaControl deinem aktuellen Design.",
      f5t: "Zehn Sprachen", f5d: "Nutze OmaControl in der Sprache, in der du denkst – vom ersten bis zum letzten Bildschirm.",
      f6t: "Bleibt in deinem Netzwerk", f6d: "Lautstärke drücken sollte nicht über eine Cloud laufen. Deine Fernbedienung spricht mit deinen Geräten in deinem eigenen Netzwerk.",
      band: "Trägt jedes Design", band_more: "+ 18 weitere",
      how_h2: "In einer Minute einsatzbereit", how_p: "Installieren, Gerät hinzufügen, drücken. Das ist das ganze Setup.",
      step1: "Schritt 01", s1t: "OmaControl installieren", s1d: "Hol dir den Build für Android, Linux oder iOS. Jede Funktion ist 30 Tage offen, ohne Karte und ohne Werbung.",
      step2: "Schritt 02", s2t: "Gerät hinzufügen", s2d: "OmaControl sucht in deinem Netzwerk nach TVs und Notebooks. Klimaanlagen kommen per IR-Sender oder eingefügtem Code dazu.",
      step3: "Schritt 03", s3t: "Kontrolle übernehmen", s3d: "Wenn die Testphase endet, gehört es dir für immer: einmalig 24 € oder ab 2 € im Monat abbezahlt. Nie Werbung.",
      cta_h2: "Teste es 30 Tage kostenlos.",
      cta_p: "Danach gehört es dir für 24 €, oder du zahlst es ab 2 € im Monat ab, bis es deins ist. Bezahlte Tarife haben keine Werbung. Kostenlose Tarife nach der Testphase laufen weiter, mit Werbung.",
      see_pricing: "Preise ansehen", legal: "Rechtliches",
      footer_tag: "Eine Fernbedienung für deine TVs, Klimaanlagen und dein Omarchy-Notebook. Über Wi-Fi oder IR.",
      footer_legal: "OmaControl ist eine unabhängige App mit dem Look & Feel von Omarchy. Nicht mit dem Omarchy-Projekt verbunden.",
      footer_theme: "Standarddesign: Ristretto"
    },
    es: {
      title: "OmaControl — Un mando para tus TVs, aires acondicionados y portátil Omarchy",
      skip: "Saltar al contenido", home: "Inicio", pricing: "Precios", download: "Descargar", support: "Soporte", open_demo: "Abrir app demo",
      q_region: "Ajustes de vista y cuenta", q_theme: "Tema", q_language: "Idioma", q_account: "Cuenta", q_signin: "Iniciar sesión", q_signout: "Cerrar sesión",
      q_account_link: "Cuenta y licencia", q_theme_title: "Elige un tema", q_lang_title: "Elige un idioma", q_theme_aria: "Cambiar tema", q_lang_aria: "Cambiar idioma", q_account_aria: "Menú de cuenta",
      eyebrow: "Un mando · Todos tus dispositivos", h1a: "Todos tus mandos.", h1b: "Una app tranquila.",
      lede: "OmaControl convierte tu teléfono en un mando para tus TVs, aires acondicionados y tu portátil Omarchy. Por Wi-Fi o IR, con el aspecto de Omarchy.",
      get_app: "Consigue OmaControl", fact1: "30 días gratis, sin tarjeta", fact2: "Sin anuncios en los planes de pago", fact3: "Android · iOS · Linux",
      show_eyebrow: "En tu teléfono", show_h2: "Esta es la app.",
      show_p: "Pantallas reales de OmaControl: tu red, el mando y el aire. Un pulgar, todos los dispositivos. Desliza para mover la escena.",
      feat_h2: "Tres mandos se convierten en uno",
      feat_p: "TVs por Wi-Fi. Aires acondicionados por IR. También tu portátil Omarchy. OmaControl los encuentra y los guarda todos en un solo lugar tranquilo.",
      f1t: "TVs por Wi-Fi", f1d: "Samsung, LG, Roku y Android TV o Google TV. Vincula una vez y tendrás flechas, volumen, canales, escritura y búsqueda por voz.",
      f2t: "Aires acondicionados por IR", f2d: "Los teléfonos con emisor IR tienen 10 protocolos de aire, un asistente de marcas, búsqueda en Flipper-IRDB y códigos IR pegados.",
      f3t: "Tu portátil Omarchy", f3d: "Vincúlalo y tu teléfono será su pantalla, panel táctil, teclado, altavoz y micrófono.",
      f4t: "23 temas de Omarchy", f4d: "Ristretto es el predeterminado. Tokyo Night, Gruvbox, Rose Pine y 19 más están aquí. En Linux, OmaControl puede seguir tu tema activo.",
      f5t: "Diez idiomas", f5d: "Usa OmaControl en el idioma en que piensas, de la primera pantalla a la última.",
      f6t: "Se queda en tu red", f6d: "Subir el volumen no debería pasar por una nube. Tu mando habla con tus dispositivos en tu propia red.",
      band: "Lleva todos los temas", band_more: "+ 18 más",
      how_h2: "Listo en un minuto", how_p: "Instala, añade un dispositivo y pulsa. Eso es toda la configuración.",
      step1: "Paso 01", s1t: "Instala OmaControl", s1d: "Descarga la versión para Android, Linux o iOS. Todas las funciones están abiertas 30 días, sin tarjeta y sin anuncios.",
      step2: "Paso 02", s2t: "Añade un dispositivo", s2d: "OmaControl busca TVs y portátiles en tu red. Añade aires acondicionados con un emisor IR o un código pegado.",
      step3: "Paso 03", s3t: "Toma el control", s3d: "Cuando acabe la prueba, es tuyo para siempre por 24 € una vez, o a plazos desde 2 € al mes. Sin anuncios, nunca.",
      cta_h2: "Pruébalo gratis 30 días.",
      cta_p: "Después es tuyo por 24 €, o págalo desde 2 € al mes hasta que sea tuyo. Los planes de pago no tienen anuncios. Los planes gratis tras la prueba siguen funcionando, con anuncios.",
      see_pricing: "Ver precios", legal: "Legal",
      footer_tag: "Un mando para tus TVs, aires acondicionados y portátil Omarchy. Por Wi-Fi o IR.",
      footer_legal: "OmaControl es una app independiente con el aspecto de Omarchy. No está afiliada al proyecto Omarchy.",
      footer_theme: "Tema predeterminado: Ristretto"
    },
    fr: {
      title: "OmaControl — Une télécommande pour vos TVs, climatiseurs et portable Omarchy",
      skip: "Aller au contenu", home: "Accueil", pricing: "Tarifs", download: "Télécharger", support: "Assistance", open_demo: "Ouvrir l'app démo",
      q_region: "Réglages d'affichage et compte", q_theme: "Thème", q_language: "Langue", q_account: "Compte", q_signin: "Se connecter", q_signout: "Se déconnecter",
      q_account_link: "Compte et licence", q_theme_title: "Choisir un thème", q_lang_title: "Choisir une langue", q_theme_aria: "Changer de thème", q_lang_aria: "Changer de langue", q_account_aria: "Menu du compte",
      eyebrow: "Une télécommande · Tous vos appareils", h1a: "Toutes vos télécommandes.", h1b: "Une app sereine.",
      lede: "OmaControl transforme votre téléphone en télécommande pour vos TVs, vos climatiseurs et votre portable Omarchy. Par Wi-Fi ou IR, dans l'esprit d'Omarchy.",
      get_app: "Obtenir OmaControl", fact1: "30 jours gratuits, sans carte", fact2: "Sans pub sur les offres payantes", fact3: "Android · iOS · Linux",
      show_eyebrow: "Sur votre téléphone", show_h2: "Voici l'app.",
      show_p: "De vrais écrans d'OmaControl : votre réseau, la télécommande et le climatiseur. Un pouce, tous les appareils. Faites défiler pour animer la scène.",
      feat_h2: "Trois télécommandes n'en font qu'une",
      feat_p: "Les TVs en Wi-Fi. Les climatiseurs en IR. Votre portable Omarchy aussi. OmaControl les trouve et les réunit dans un seul endroit paisible.",
      f1t: "TVs en Wi-Fi", f1d: "Samsung, LG, Roku et Android TV ou Google TV. Associez une fois, puis profitez des flèches, du volume, des chaînes, de la saisie et de la recherche vocale.",
      f2t: "Climatiseurs en IR", f2d: "Les téléphones avec émetteur IR ont 10 protocoles de clim, un assistant de marques, la recherche Flipper-IRDB et des codes IR collés.",
      f3t: "Votre portable Omarchy", f3d: "Associez-le et votre téléphone devient son écran, son pavé tactile, son clavier, son haut-parleur et son micro.",
      f4t: "23 thèmes Omarchy", f4d: "Ristretto par défaut. Tokyo Night, Gruvbox, Rose Pine et 19 autres sont là. Sous Linux, OmaControl peut suivre votre thème actuel.",
      f5t: "Dix langues", f5d: "Utilisez OmaControl dans la langue dans laquelle vous pensez, du premier au dernier écran.",
      f6t: "Reste sur votre réseau", f6d: "Régler le volume ne devrait pas passer par un cloud. Votre télécommande parle à vos appareils sur votre propre réseau.",
      band: "Porte tous les thèmes", band_more: "+ 18 de plus",
      how_h2: "Prêt en une minute", how_p: "Installez, ajoutez un appareil, appuyez. C'est toute l'installation.",
      step1: "Étape 01", s1t: "Installer OmaControl", s1d: "Prenez la version Android, Linux ou iOS. Toutes les fonctions sont ouvertes 30 jours, sans carte et sans pub.",
      step2: "Étape 02", s2t: "Ajouter un appareil", s2d: "OmaControl cherche les TVs et les portables sur votre réseau. Ajoutez les climatiseurs avec un émetteur IR ou un code collé.",
      step3: "Étape 03", s3t: "Prendre le contrôle", s3d: "À la fin de l'essai, il est à vous pour toujours pour 24 € en une fois, ou payé à partir de 2 € par mois. Sans pub, jamais.",
      cta_h2: "Essayez-le 30 jours gratuitement.",
      cta_p: "Ensuite, il est à vous pour 24 €, ou payez à partir de 2 € par mois jusqu'à ce qu'il vous appartienne. Les offres payantes n'ont pas de pub. Les offres gratuites après l'essai continuent de fonctionner, avec de la pub.",
      see_pricing: "Voir les tarifs", legal: "Mentions légales",
      footer_tag: "Une télécommande pour vos TVs, climatiseurs et portable Omarchy. Par Wi-Fi ou IR.",
      footer_legal: "OmaControl est une app indépendante avec l'apparence d'Omarchy. Non affiliée au projet Omarchy.",
      footer_theme: "Thème par défaut : Ristretto"
    },
    hi: {
      title: "OmaControl — अपने TV, AC और Omarchy लैपटॉप के लिए एक रिमोट",
      skip: "मुख्य सामग्री पर जाएँ", home: "होम", pricing: "कीमतें", download: "डाउनलोड", support: "सहायता", open_demo: "डेमो ऐप खोलें",
      q_region: "डिस्प्ले सेटिंग और खाता", q_theme: "थीम", q_language: "भाषा", q_account: "खाता", q_signin: "साइन इन करें", q_signout: "साइन आउट करें",
      q_account_link: "खाता और लाइसेंस", q_theme_title: "थीम चुनें", q_lang_title: "भाषा चुनें", q_theme_aria: "थीम बदलें", q_lang_aria: "भाषा बदलें", q_account_aria: "खाता मेन्यू",
      eyebrow: "एक रिमोट · हर डिवाइस", h1a: "आपके सारे रिमोट।", h1b: "एक शांत ऐप।",
      lede: "OmaControl आपके फ़ोन को आपके TV, AC और Omarchy लैपटॉप के लिए रिमोट बना देता है। Wi-Fi या IR से, Omarchy के अंदाज़ में।",
      get_app: "OmaControl पाएँ", fact1: "30 दिन मुफ़्त, कोई कार्ड नहीं", fact2: "पेड प्लान में कोई विज्ञापन नहीं", fact3: "Android · iOS · Linux",
      show_eyebrow: "आपके फ़ोन पर", show_h2: "यह है ऐप।",
      show_p: "OmaControl की असली स्क्रीन: आपका नेटवर्क, रिमोट और AC। एक उँगली, हर डिवाइस। सीन हिलाने के लिए स्क्रॉल करें।",
      feat_h2: "तीन रिमोट, एक ऐप",
      feat_p: "TV Wi-Fi पर। AC IR पर। आपका Omarchy लैपटॉप भी। OmaControl उन्हें ढूँढता है और सबको एक शांत जगह रखता है।",
      f1t: "Wi-Fi पर TV", f1d: "Samsung, LG, Roku और Android TV या Google TV। एक बार जोड़ें, फिर तीर, वॉल्यूम, चैनल, टाइपिंग और वॉइस सर्च पाएँ।",
      f2t: "IR पर AC", f2d: "IR ब्लास्टर वाले फ़ोन को 10 AC प्रोटोकॉल, ब्रांड विज़ार्ड, Flipper-IRDB खोज और पेस्ट किए IR कोड मिलते हैं।",
      f3t: "आपका Omarchy लैपटॉप", f3d: "इसे जोड़ें और आपका फ़ोन बन जाता है इसकी स्क्रीन, ट्रैकपैड, कीबोर्ड, स्पीकर और माइक।",
      f4t: "23 Omarchy थीम", f4d: "Ristretto डिफ़ॉल्ट है। Tokyo Night, Gruvbox, Rose Pine और 19 और यहाँ हैं। Linux पर OmaControl आपकी मौजूदा थीम के साथ चल सकता है।",
      f5t: "दस भाषाएँ", f5d: "OmaControl को उस भाषा में चलाएँ जिसमें आप सोचते हैं, पहली स्क्रीन से आख़िरी तक।",
      f6t: "आपके नेटवर्क पर ही रहता है", f6d: "वॉल्यूम दबाने के लिए क्लाउड से जाना ठीक नहीं। आपका रिमोट आपके नेटवर्क पर आपके डिवाइस से बात करता है।",
      band: "हर थीम में ढलता है", band_more: "+ 18 और",
      how_h2: "एक मिनट में तैयार", how_p: "इंस्टॉल करें, डिवाइस जोड़ें, बटन दबाएँ। बस इतनी ही सेटिंग है।",
      step1: "चरण 01", s1t: "OmaControl इंस्टॉल करें", s1d: "Android, Linux या iOS के लिए बिल्ड लें। हर फ़ीचर 30 दिन खुला है, बिना कार्ड और बिना विज्ञापन।",
      step2: "चरण 02", s2t: "डिवाइस जोड़ें", s2d: "OmaControl आपके नेटवर्क में TV और लैपटॉप ढूँढता है। AC को IR ब्लास्टर या पेस्ट किए कोड से जोड़ें।",
      step3: "चरण 03", s3t: "कंट्रोल करें", s3d: "ट्रायल ख़त्म होने पर, इसे हमेशा के लिए €24 में एक बार खरीदें, या €2 प्रति माह से चुकाएँ। कभी विज्ञापन नहीं।",
      cta_h2: "30 दिन मुफ़्त आज़माएँ।",
      cta_p: "फिर इसे €24 में अपना बनाएँ, या जब तक आपका न हो €2 प्रति माह से चुकाएँ। पेड प्लान में विज्ञापन नहीं। ट्रायल के बाद मुफ़्त प्लान चलते रहते हैं, विज्ञापन के साथ।",
      see_pricing: "कीमतें देखें", legal: "कानूनी",
      footer_tag: "आपके TV, AC और Omarchy लैपटॉप के लिए एक रिमोट। Wi-Fi या IR से।",
      footer_legal: "OmaControl एक स्वतंत्र ऐप है, Omarchy के लुक और फ़ील के साथ। Omarchy प्रोजेक्ट से जुड़ा नहीं है।",
      footer_theme: "डिफ़ॉल्ट थीम: Ristretto"
    },
    it: {
      title: "OmaControl — Un telecomando per TV, condizionatori e laptop Omarchy",
      skip: "Vai al contenuto", home: "Home", pricing: "Prezzi", download: "Scarica", support: "Supporto", open_demo: "Apri app demo",
      q_region: "Impostazioni di visualizzazione e account", q_theme: "Tema", q_language: "Lingua", q_account: "Account", q_signin: "Accedi", q_signout: "Esci",
      q_account_link: "Account e licenza", q_theme_title: "Scegli un tema", q_lang_title: "Scegli una lingua", q_theme_aria: "Cambia tema", q_lang_aria: "Cambia lingua", q_account_aria: "Menu account",
      eyebrow: "Un telecomando · Ogni dispositivo", h1a: "Tutti i tuoi telecomandi.", h1b: "Una sola app, tranquilla.",
      lede: "OmaControl trasforma il telefono in un telecomando per TV, condizionatori e laptop Omarchy. Via Wi-Fi o IR, nello stile di Omarchy.",
      get_app: "Ottieni OmaControl", fact1: "30 giorni gratis, senza carta", fact2: "Niente pubblicità nei piani a pagamento", fact3: "Android · iOS · Linux",
      show_eyebrow: "Sul tuo telefono", show_h2: "Questa è l'app.",
      show_p: "Schermate reali di OmaControl: la tua rete, il telecomando e il condizionatore. Un pollice, ogni dispositivo. Scorri per muovere la scena.",
      feat_h2: "Tre telecomandi diventano uno",
      feat_p: "TV via Wi-Fi. Condizionatori via IR. Anche il tuo laptop Omarchy. OmaControl li trova e li riunisce in un unico posto tranquillo.",
      f1t: "TV via Wi-Fi", f1d: "Samsung, LG, Roku e Android TV o Google TV. Abbina una volta, poi hai frecce, volume, canali, digitazione e ricerca vocale.",
      f2t: "Condizionatori via IR", f2d: "I telefoni con trasmettitore IR hanno 10 protocolli AC, una procedura guidata per marca, ricerca Flipper-IRDB e codici IR incollati.",
      f3t: "Il tuo laptop Omarchy", f3d: "Abbinalo e il telefono diventa il suo schermo, touchpad, tastiera, altoparlante e microfono.",
      f4t: "23 temi Omarchy", f4d: "Ristretto è il predefinito. Tokyo Night, Gruvbox, Rose Pine e altri 19 sono qui. Su Linux, OmaControl può seguire il tuo tema attivo.",
      f5t: "Dieci lingue", f5d: "Usa OmaControl nella lingua in cui pensi, dalla prima all'ultima schermata.",
      f6t: "Resta sulla tua rete", f6d: "Alzare il volume non dovrebbe passare da un cloud. Il telecomando parla con i tuoi dispositivi sulla tua rete.",
      band: "Indossa ogni tema", band_more: "+ altri 18",
      how_h2: "Pronto in un minuto", how_p: "Installa, aggiungi un dispositivo, premi. Tutto qui.",
      step1: "Passo 01", s1t: "Installa OmaControl", s1d: "Scarica la build per Android, Linux o iOS. Ogni funzione è aperta per 30 giorni, senza carta e senza pubblicità.",
      step2: "Passo 02", s2t: "Aggiungi un dispositivo", s2d: "OmaControl cerca TV e laptop sulla tua rete. Aggiungi i condizionatori con un trasmettitore IR o un codice incollato.",
      step3: "Passo 03", s3t: "Prendi il controllo", s3d: "Alla fine della prova, è tuo per sempre a 24 € in una volta, o a rate da 2 € al mese. Mai pubblicità.",
      cta_h2: "Provalo gratis per 30 giorni.",
      cta_p: "Poi è tuo per 24 €, o lo paghi da 2 € al mese finché non è tuo. I piani a pagamento non hanno pubblicità. I piani gratuiti dopo la prova continuano a funzionare, con pubblicità.",
      see_pricing: "Vedi i prezzi", legal: "Note legali",
      footer_tag: "Un telecomando per TV, condizionatori e laptop Omarchy. Via Wi-Fi o IR.",
      footer_legal: "OmaControl è un'app indipendente con lo stile di Omarchy. Non è affiliata al progetto Omarchy.",
      footer_theme: "Tema predefinito: Ristretto"
    },
    ja: {
      title: "OmaControl — TV、エアコン、Omarchy ノートPC をひとつのリモコンで",
      skip: "コンテンツへスキップ", home: "ホーム", pricing: "料金", download: "ダウンロード", support: "サポート", open_demo: "デモアプリを開く",
      q_region: "表示設定とアカウント", q_theme: "テーマ", q_language: "言語", q_account: "アカウント", q_signin: "サインイン", q_signout: "サインアウト",
      q_account_link: "アカウントとライセンス", q_theme_title: "テーマを選ぶ", q_lang_title: "言語を選ぶ", q_theme_aria: "テーマを変更", q_lang_aria: "言語を変更", q_account_aria: "アカウントメニュー",
      eyebrow: "ひとつのリモコン · すべてのデバイス", h1a: "すべてのリモコンを、", h1b: "ひとつの穏やかなアプリに。",
      lede: "OmaControl は、スマートフォンを TV、エアコン、Omarchy ノートPC のリモコンに変えます。Wi-Fi または IR で、Omarchy のルック＆フィールのまま。",
      get_app: "OmaControl を入手", fact1: "30 日間無料、カード不要", fact2: "有料プランは広告なし", fact3: "Android · iOS · Linux",
      show_eyebrow: "スマートフォンで", show_h2: "これがアプリです。",
      show_p: "OmaControl の実際の画面：ネットワーク、リモコン、エアコン。親指ひとつで、すべてのデバイス。スクロールでシーンが動きます。",
      feat_h2: "3 つのリモコンが 1 つに",
      feat_p: "TV は Wi-Fi で。エアコンは IR で。Omarchy ノートPC も。OmaControl が見つけて、静かな 1 か所にまとめます。",
      f1t: "Wi-Fi 経由の TV", f1d: "Samsung、LG、Roku、Android TV または Google TV。一度ペアリングすれば、十字キー、音量、チャンネル、文字入力、音声検索が使えます。",
      f2t: "IR 経由のエアコン", f2d: "IR ブラスター搭載のスマートフォンで、10 種類のエアコンプロトコル、ブランドウィザード、Flipper-IRDB 検索、貼り付けた IR コードに対応。",
      f3t: "Omarchy ノートPC", f3d: "ペアリングすると、スマートフォンが画面、トラックパッド、キーボード、スピーカー、マイクになります。",
      f4t: "23 種類の Omarchy テーマ", f4d: "既定は Ristretto。Tokyo Night、Gruvbox、Rose Pine など全 23 種。Linux では、OmaControl が現在のテーマに追従できます。",
      f5t: "10 言語", f5d: "最初の画面から最後の画面まで、考える言語で OmaControl を使えます。",
      f6t: "ネットワーク内だけで完結", f6d: "音量を押すたびにクラウドを通す必要はありません。リモコンは、同じネットワーク上のデバイスと直接通信します。",
      band: "どのテーマも着こなす", band_more: "ほか 18 種類",
      how_h2: "1 分で使い始められます", how_p: "インストールして、デバイスを追加して、押す。準備はそれだけです。",
      step1: "ステップ 01", s1t: "OmaControl をインストール", s1d: "Android、Linux、iOS のビルドを入手。すべての機能が 30 日間、カード不要・広告なしで使えます。",
      step2: "ステップ 02", s2t: "デバイスを追加", s2d: "OmaControl がネットワーク内の TV とノートPC を探します。エアコンは IR ブラスターまたは貼り付けたコードで追加します。",
      step3: "ステップ 03", s3t: "操作する", s3d: "試用期間が終わったら、24 ユーロの一回払いでずっとあなたのもの。または月 2 ユーロから分割できます。広告は一切なし。",
      cta_h2: "30 日間無料で試せます。",
      cta_p: "その後は 24 ユーロで購入するか、月 2 ユーロから支払って自分のものに。有料プランは広告なし。試用後の無料プランも、広告付きで使えます。",
      see_pricing: "料金を見る", legal: "法的情報",
      footer_tag: "TV、エアコン、Omarchy ノートPC のためのひとつのリモコン。Wi-Fi または IR で。",
      footer_legal: "OmaControl は Omarchy のルック＆フィールを持つ独立したアプリです。Omarchy プロジェクトとの提携はありません。",
      footer_theme: "既定のテーマ：Ristretto"
    },
    pt: {
      title: "OmaControl — Um controle remoto para suas TVs, ares-condicionados e notebook Omarchy",
      skip: "Ir para o conteúdo", home: "Início", pricing: "Preços", download: "Baixar", support: "Suporte", open_demo: "Abrir app demo",
      q_region: "Ajustes de exibição e conta", q_theme: "Tema", q_language: "Idioma", q_account: "Conta", q_signin: "Entrar", q_signout: "Sair",
      q_account_link: "Conta e licença", q_theme_title: "Escolha um tema", q_lang_title: "Escolha um idioma", q_theme_aria: "Mudar tema", q_lang_aria: "Mudar idioma", q_account_aria: "Menu da conta",
      eyebrow: "Um controle · Cada aparelho", h1a: "Todos os seus controles.", h1b: "Um app tranquilo.",
      lede: "O OmaControl transforma seu celular em um controle para suas TVs, ares-condicionados e notebook Omarchy. Por Wi-Fi ou IR, no visual do Omarchy.",
      get_app: "Obter OmaControl", fact1: "30 dias grátis, sem cartão", fact2: "Sem anúncios nos planos pagos", fact3: "Android · iOS · Linux",
      show_eyebrow: "No seu celular", show_h2: "Este é o app.",
      show_p: "Telas reais do OmaControl: sua rede, o controle e o ar-condicionado. Um polegar, cada aparelho. Role para mover a cena.",
      feat_h2: "Três controles viram um",
      feat_p: "TVs por Wi-Fi. Ares-condicionados por IR. Seu notebook Omarchy também. O OmaControl encontra todos e os mantém em um só lugar tranquilo.",
      f1t: "TVs por Wi-Fi", f1d: "Samsung, LG, Roku e Android TV ou Google TV. Pareie uma vez e tenha setas, volume, canais, digitação e busca por voz.",
      f2t: "Ares-condicionados por IR", f2d: "Celulares com emissor IR têm 10 protocolos de ar, assistente de marcas, busca no Flipper-IRDB e códigos IR colados.",
      f3t: "Seu notebook Omarchy", f3d: "Pareie e o celular vira tela, touchpad, teclado, alto-falante e microfone dele.",
      f4t: "23 temas Omarchy", f4d: "Ristretto é o padrão. Tokyo Night, Gruvbox, Rose Pine e mais 19 estão aqui. No Linux, o OmaControl pode seguir o tema ativo.",
      f5t: "Dez idiomas", f5d: "Use o OmaControl no idioma em que você pensa, da primeira à última tela.",
      f6t: "Fica na sua rede", f6d: "Aumentar o volume não deveria passar por uma nuvem. Seu controle fala com seus aparelhos na sua própria rede.",
      band: "Combina com todos os temas", band_more: "+ 18 a mais",
      how_h2: "Pronto em um minuto", how_p: "Instale, adicione um aparelho, aperte. É só isso.",
      step1: "Passo 01", s1t: "Instale o OmaControl", s1d: "Baixe a versão para Android, Linux ou iOS. Todos os recursos ficam abertos por 30 dias, sem cartão e sem anúncios.",
      step2: "Passo 02", s2t: "Adicione um aparelho", s2d: "O OmaControl procura TVs e notebooks na sua rede. Adicione ares-condicionados com um emissor IR ou um código colado.",
      step3: "Passo 03", s3t: "Assuma o controle", s3d: "Ao fim do teste, é seu para sempre por €24 uma vez, ou pague a partir de €2 por mês. Sem anúncios, nunca.",
      cta_h2: "Teste grátis por 30 dias.",
      cta_p: "Depois é seu por €24, ou pague a partir de €2 por mês até ser seu. Planos pagos não têm anúncios. Planos grátis após o teste continuam funcionando, com anúncios.",
      see_pricing: "Ver preços", legal: "Jurídico",
      footer_tag: "Um controle para suas TVs, ares-condicionados e notebook Omarchy. Por Wi-Fi ou IR.",
      footer_legal: "O OmaControl é um app independente com o visual do Omarchy. Não é afiliado ao projeto Omarchy.",
      footer_theme: "Tema padrão: Ristretto"
    },
    ru: {
      title: "OmaControl — один пульт для телевизоров, кондиционеров и ноутбука Omarchy",
      skip: "Перейти к содержимому", home: "Главная", pricing: "Цены", download: "Скачать", support: "Поддержка", open_demo: "Открыть демо-приложение",
      q_region: "Настройки отображения и аккаунт", q_theme: "Тема", q_language: "Язык", q_account: "Аккаунт", q_signin: "Войти", q_signout: "Выйти",
      q_account_link: "Аккаунт и лицензия", q_theme_title: "Выберите тему", q_lang_title: "Выберите язык", q_theme_aria: "Сменить тему", q_lang_aria: "Сменить язык", q_account_aria: "Меню аккаунта",
      eyebrow: "Один пульт · Все устройства", h1a: "Все ваши пульты.", h1b: "Одно спокойное приложение.",
      lede: "OmaControl превращает телефон в пульт для телевизоров, кондиционеров и ноутбука Omarchy. По Wi-Fi или ИК, в стиле Omarchy.",
      get_app: "Скачать OmaControl", fact1: "30 дней бесплатно, без карты", fact2: "Без рекламы в платных тарифах", fact3: "Android · iOS · Linux",
      show_eyebrow: "В вашем телефоне", show_h2: "Вот это приложение.",
      show_p: "Настоящие экраны OmaControl: ваша сеть, пульт и кондиционер. Один палец — все устройства. Прокрутите, чтобы оживить сцену.",
      feat_h2: "Три пульта становятся одним",
      feat_p: "Телевизоры по Wi-Fi. Кондиционеры по ИК. И ноутбук Omarchy. OmaControl находит их и собирает в одном тихом месте.",
      f1t: "Телевизоры по Wi-Fi", f1d: "Samsung, LG, Roku, Android TV или Google TV. Подключите один раз — и получайте стрелки, громкость, каналы, ввод текста и голосовой поиск.",
      f2t: "Кондиционеры по ИК", f2d: "Телефоны с ИК-передатчиком получают 10 протоколов кондиционеров, мастер брендов, поиск по Flipper-IRDB и вставленные ИК-коды.",
      f3t: "Ваш ноутбук Omarchy", f3d: "Подключите его — и телефон станет экраном, тачпадом, клавиатурой, динамиком и микрофоном.",
      f4t: "23 темы Omarchy", f4d: "Ristretto — по умолчанию. Tokyo Night, Gruvbox, Rose Pine и ещё 19 уже здесь. В Linux OmaControl может следовать вашей текущей теме.",
      f5t: "Десять языков", f5d: "Пользуйтесь OmaControl на языке, на котором думаете, от первого экрана до последнего.",
      f6t: "Остаётся в вашей сети", f6d: "Громкость не должна идти через облако. Пульт общается с устройствами в вашей собственной сети.",
      band: "Носит любую тему", band_more: "+ ещё 18",
      how_h2: "Готово за минуту", how_p: "Установите, добавьте устройство, нажимайте. Вот и вся настройка.",
      step1: "Шаг 01", s1t: "Установите OmaControl", s1d: "Скачайте сборку для Android, Linux или iOS. Все функции открыты 30 дней, без карты и без рекламы.",
      step2: "Шаг 02", s2t: "Добавьте устройство", s2d: "OmaControl ищет телевизоры и ноутбуки в вашей сети. Кондиционеры добавляются через ИК-передатчик или вставленный код.",
      step3: "Шаг 03", s3t: "Управляйте", s3d: "Когда пробный период закончится, приложение ваше навсегда за 24 € разово или в рассрочку от 2 € в месяц. Без рекламы — всегда.",
      cta_h2: "Попробуйте бесплатно 30 дней.",
      cta_p: "Потом оно ваше за 24 € или в рассрочку от 2 € в месяц, пока не станет вашим. В платных тарифах нет рекламы. Бесплатные тарифы после пробного периода продолжают работать, с рекламой.",
      see_pricing: "Посмотреть цены", legal: "Правовая информация",
      footer_tag: "Один пульт для телевизоров, кондиционеров и ноутбука Omarchy. По Wi-Fi или ИК.",
      footer_legal: "OmaControl — независимое приложение в стиле Omarchy. Не связано с проектом Omarchy.",
      footer_theme: "Тема по умолчанию: Ristretto"
    },
    tr: {
      title: "OmaControl — TV'leriniz, klimalarınız ve Omarchy dizüstü için tek kumanda",
      skip: "İçeriğe atla", home: "Ana sayfa", pricing: "Fiyatlar", download: "İndir", support: "Destek", open_demo: "Demo uygulamayı aç",
      q_region: "Görünüm ayarları ve hesap", q_theme: "Tema", q_language: "Dil", q_account: "Hesap", q_signin: "Giriş yap", q_signout: "Çıkış yap",
      q_account_link: "Hesap ve lisans", q_theme_title: "Bir tema seçin", q_lang_title: "Bir dil seçin", q_theme_aria: "Temayı değiştir", q_lang_aria: "Dili değiştir", q_account_aria: "Hesap menüsü",
      eyebrow: "Tek kumanda · Her cihaz", h1a: "Tüm kumandalarınız.", h1b: "Sakin bir uygulama.",
      lede: "OmaControl, telefonunuzu TV'leriniz, klimalarınız ve Omarchy dizüstünüz için kumandaya dönüştürür. Wi-Fi veya IR ile, Omarchy'nin görünümünde.",
      get_app: "OmaControl'u edinin", fact1: "30 gün ücretsiz, kart yok", fact2: "Ücretli planlarda reklam yok", fact3: "Android · iOS · Linux",
      show_eyebrow: "Telefonunuzda", show_h2: "Uygulama bu.",
      show_p: "OmaControl'den gerçek ekranlar: ağınız, kumanda ve klima. Tek başparmak, her cihaz. Sahneyi oynatmak için kaydırın.",
      feat_h2: "Üç kumanda tek olur",
      feat_p: "TV'ler Wi-Fi ile. Klimalar IR ile. Omarchy dizüstünüz de. OmaControl hepsini bulur ve sakin bir yerde toplar.",
      f1t: "Wi-Fi ile TV'ler", f1d: "Samsung, LG, Roku ve Android TV ya da Google TV. Bir kez eşleştirin; oklar, ses, kanallar, yazma ve sesli arama sizin olsun.",
      f2t: "IR ile klimalar", f2d: "IR vericili telefonlarda 10 klima protokolü, marka sihirbazı, Flipper-IRDB araması ve yapıştırılan IR kodları var.",
      f3t: "Omarchy dizüstünüz", f3d: "Eşleştirin; telefonunuz onun ekranı, dokunmatik yüzeyi, klavyesi, hoparlörü ve mikrofonu olsun.",
      f4t: "23 Omarchy teması", f4d: "Varsayılan Ristretto. Tokyo Night, Gruvbox, Rose Pine ve 19 tema daha burada. Linux'ta OmaControl canlı temanızı izleyebilir.",
      f5t: "On dil", f5d: "OmaControl'u düşündüğünüz dilde kullanın, ilk ekrandan son ekrana kadar.",
      f6t: "Ağınızda kalır", f6d: "Ses açmak bir buluttan geçmemeli. Kumandanız kendi ağınızdaki cihazlarla konuşur.",
      band: "Her temayı giyer", band_more: "+ 18 tane daha",
      how_h2: "Bir dakikada hazır", how_p: "Kurun, cihaz ekleyin, düğmelere basın. Kurulumun tamamı bu.",
      step1: "Adım 01", s1t: "OmaControl'u kurun", s1d: "Android, Linux veya iOS yapısını alın. Her özellik 30 gün açık, kart yok ve reklam yok.",
      step2: "Adım 02", s2t: "Cihaz ekleyin", s2d: "OmaControl ağınızda TV ve dizüstü arar. Klimaları IR verici veya yapıştırılan kodla ekleyin.",
      step3: "Adım 03", s3t: "Kumandayı alın", s3d: "Deneme bitince, tek seferde 24 € ile sonsuza dek sizin olsun ya da ayda 2 €'dan başlayarak ödeyin. Asla reklam yok.",
      cta_h2: "30 gün ücretsiz deneyin.",
      cta_p: "Sonra 24 € ile sizin olsun ya da sizinki olana kadar ayda 2 €'dan başlayarak ödeyin. Ücretli planlarda reklam yok. Denemeden sonra ücretsiz planlar reklamlı olarak çalışmaya devam eder.",
      see_pricing: "Fiyatlara bak", legal: "Yasal",
      footer_tag: "TV'leriniz, klimalarınız ve Omarchy dizüstünüz için tek kumanda. Wi-Fi veya IR ile.",
      footer_legal: "OmaControl, Omarchy'nin görünümüne sahip bağımsız bir uygulamadır. Omarchy projesiyle bağlantılı değildir.",
      footer_theme: "Varsayılan tema: Ristretto"
    },
    zh: {
      title: "OmaControl — 一个遥控器，掌控电视、空调和 Omarchy 笔记本",
      skip: "跳到正文", home: "首页", pricing: "价格", download: "下载", support: "支持", open_demo: "打开演示应用",
      q_region: "显示设置与账户", q_theme: "主题", q_language: "语言", q_account: "账户", q_signin: "登录", q_signout: "退出登录",
      q_account_link: "账户与许可", q_theme_title: "选择主题", q_lang_title: "选择语言", q_theme_aria: "更换主题", q_lang_aria: "更换语言", q_account_aria: "账户菜单",
      eyebrow: "一个遥控器 · 掌控所有设备", h1a: "所有遥控器，", h1b: "一个安静的 App。",
      lede: "OmaControl 把你的手机变成电视、空调和 Omarchy 笔记本的遥控器。通过 Wi-Fi 或红外，延续 Omarchy 的观感与风格。",
      get_app: "获取 OmaControl", fact1: "30 天免费，无需银行卡", fact2: "付费方案无广告", fact3: "Android · iOS · Linux",
      show_eyebrow: "在你的手机上", show_h2: "这就是 App。",
      show_p: "OmaControl 的真实界面：你的网络、遥控器和空调。一根拇指，掌控所有设备。滚动页面可切换场景。",
      feat_h2: "三个遥控器合为一个",
      feat_p: "电视走 Wi-Fi，空调走红外，Omarchy 笔记本也一样。OmaControl 找到它们，并统一放在一个安静的地方。",
      f1t: "通过 Wi-Fi 控制电视", f1d: "支持 Samsung、LG、Roku、Android TV 或 Google TV。配对一次，即可使用方向键、音量、频道、输入和语音搜索。",
      f2t: "通过红外控制空调", f2d: "带红外发射器的手机支持 10 种空调协议、品牌向导、Flipper-IRDB 搜索和粘贴红外码。",
      f3t: "你的 Omarchy 笔记本", f3d: "配对后，手机就是它的屏幕、触控板、键盘、扬声器和麦克风。",
      f4t: "23 款 Omarchy 主题", f4d: "默认是 Ristretto。Tokyo Night、Gruvbox、Rose Pine 等 19 款也都在。在 Linux 上，OmaControl 可以跟随系统当前主题。",
      f5t: "十种语言", f5d: "用你思考的语言使用 OmaControl，从第一个界面到最后一个界面。",
      f6t: "只在你的网络内", f6d: "调节音量不该经过云端。遥控器只与你网络中的设备通信。",
      band: "百搭每一款主题", band_more: "另有 18 款",
      how_h2: "一分钟即可上手", how_p: "安装、添加设备、按下按键。设置就这么简单。",
      step1: "第 01 步", s1t: "安装 OmaControl", s1d: "获取 Android、Linux 或 iOS 版本。所有功能 30 天内全部开放，无需银行卡，也没有广告。",
      step2: "第 02 步", s2t: "添加设备", s2d: "OmaControl 会在网络中搜索电视和笔记本。带红外发射器的手机或粘贴的代码可添加空调。",
      step3: "第 03 步", s3t: "开始掌控", s3d: "试用结束后，一次性支付 €24 即可永久拥有，也可从每月 €2 起分期付清。永远没有广告。",
      cta_h2: "免费试用 30 天。",
      cta_p: "之后支付 €24 即可永久拥有，或从每月 €2 起分期支付，直到付清。付费方案没有广告。试用后的免费方案仍可使用，但会显示广告。",
      see_pricing: "查看价格", legal: "法律信息",
      footer_tag: "一个遥控器，掌控电视、空调和 Omarchy 笔记本。通过 Wi-Fi 或红外。",
      footer_legal: "OmaControl 是一款独立应用，采用 Omarchy 的观感与风格，与 Omarchy 项目无关。",
      footer_theme: "默认主题：Ristretto"
    }
  };

  function norm(s) { return String(s).replace(/\s+/g, " ").trim(); }
  function byClass(root, sel) { return root.querySelector(sel); }
  function el(tag, cls) {
    var n = document.createElement(tag);
    if (cls) n.className = cls;
    return n;
  }
  function langByCode(code) {
    for (var i = 0; i < LANGS.length; i++) if (LANGS[i].code === code) return LANGS[i];
    return null;
  }
  function themeById(id) {
    for (var i = 0; i < THEMES.length; i++) if (THEMES[i].id === id) return THEMES[i];
    return THEMES[0];
  }
  function currentLang() {
    try {
      var v = localStorage.getItem(LANG_KEY);
      if (v && langByCode(v)) return v;
    } catch (e) {}
    return "en";
  }
  function t(id) {
    var code = currentLang();
    var dict = I18N[code];
    if (dict && dict[id]) return dict[id];
    return SRC[id] || "";
  }

  /* ---------- Demo state (account + theme) ---------- */

  function readDemo() {
    try {
      var raw = localStorage.getItem(DEMO_KEY);
      if (!raw) return null;
      var d = JSON.parse(raw);
      return d && typeof d === "object" ? d : null;
    } catch (e) { return null; }
  }
  function writeDemo(d) {
    try { localStorage.setItem(DEMO_KEY, JSON.stringify(d)); } catch (e) {}
  }
  function pad2(n) { return (n < 10 ? "0" : "") + n; }
  function isoDate(d) { return d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate()); }
  function addMonths(d, n) {
    var x = new Date(d.getFullYear(), d.getMonth() + n, 1);
    var last = new Date(x.getFullYear(), x.getMonth() + 1, 0).getDate();
    x.setDate(Math.min(d.getDate(), last));
    return x;
  }
  function newKey() {
    var hex = "0123456789ABCDEF", s = "OC-";
    for (var g = 0; g < 4; g++) {
      if (g) s += "-";
      for (var i = 0; i < 4; i++) s += hex.charAt(Math.floor(Math.random() * 16));
    }
    return s;
  }
  function seedDemo() {
    var today = new Date();
    var start = isoDate(addMonths(today, -2));
    var one = isoDate(addMonths(today, -1));
    return {
      account: { name: "Alex Rivera", email: "alex@omacontrol.app" },
      signed_out: false,
      license: {
        plan: "monthly", monthly: 10, started_at: start, key: newKey(),
        payments: [{ amount: 10, at: start }, { amount: 10, at: one }]
      },
      devices: [
        { id: "laptop", name: "Oomarchy", kind: "laptop", brand: "Omarchy", detail: "192.168.1.110", status: "online" },
        { id: "tv-living", name: "Samsung TV", kind: "tv", brand: "Samsung", detail: "Tizen · IR", status: "online" },
        { id: "tv-freebox", name: "Freebox Player POP", kind: "tv", brand: "Freebox", detail: "Android TV", status: "online" },
        { id: "ac-bedroom", name: "Cecotec AC", kind: "ac", brand: "Cecotec", detail: "NEC 00FF02FD · IR", status: "online" }
      ],
      theme: "ristretto", language: "English", channel: "stable", tv: [],
      ac: { on: true, target: 25, mode: "Cool", fan: "High", swing: true, room: 24, timer: false, sleep: false },
      laptop: { connected: true, brightness: 23, volume: 45, typing: false, audio: true, mic: false, air: false, full: false },
      archived: [], host_connected: false
    };
  }
  function guestSeed() {
    var d = seedDemo();
    d.account = null;
    d.signed_out = true;
    return d;
  }
  function storedThemeId() {
    var d = readDemo();
    return d && d.theme ? themeById(d.theme).id : "ristretto";
  }
  function signedInState() {
    var d = readDemo();
    return d && d.account && !d.signed_out ? d : null;
  }
  function initials(name) {
    var parts = String(name || "").trim().split(/\s+/);
    var a = parts[0] ? parts[0].charAt(0) : "?";
    var b = parts[1] ? parts[1].charAt(0) : "";
    return (a + b).toUpperCase();
  }

  /* ---------- Text-node translation for header, main and footer ---------- */

  var TEXT_TO_ID = {};
  Object.keys(SRC).forEach(function (id) { TEXT_TO_ID[norm(SRC[id])] = id; });
  var TEXT_NODES = [];
  var ORIG_TITLE = document.title;

  function collectText() {
    TEXT_NODES = [];
    var roots = [];
    [".site-header", "main", ".site-footer"].forEach(function (sel) {
      var r = document.querySelector(sel);
      if (r) roots.push(r);
    });
    roots.forEach(function (root) {
      var walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
      var n;
      while ((n = walker.nextNode())) {
        var p = n.parentNode;
        if (!p || !p.tagName) continue;
        var tag = p.tagName.toLowerCase();
        if (tag === "script" || tag === "style" || tag === "noscript" || tag === "textarea" || tag === "svg") continue;
        if (p.closest && p.closest(".site-quick, [data-bw-island]")) continue;
        var key = norm(n.nodeValue);
        if (!key) continue;
        var id = TEXT_TO_ID[key];
        if (!id) continue;
        var lead = n.nodeValue.match(/^\s*/)[0];
        var trail = n.nodeValue.match(/\s*$/)[0];
        TEXT_NODES.push({ node: n, orig: n.nodeValue, lead: lead, trail: trail, id: id });
      }
    });
  }

  /* ---------- Build the quick bar ---------- */

  var ui = null;

  function buildQuickbar() {
    var header = document.querySelector(".site-header");
    if (!header || document.querySelector(".site-quick")) return;
    var bar = el("div", "site-quick");
    bar.setAttribute("role", "region");
    bar.setAttribute("data-i18n-aria", "q_region");
    var inner = el("div", "container site-quick__inner");
    bar.appendChild(inner);

    // Theme menu
    var td = el("details", "quick quick--theme");
    var ts = el("summary", "quick__summary");
    ts.innerHTML = '<span class="quick__swatch" aria-hidden="true"></span><span class="quick__label" data-i18n="q_theme"></span><span class="quick__value"></span><span class="quick__caret" aria-hidden="true"></span>';
    td.appendChild(ts);
    var tp = el("div", "quick__panel");
    var tt = el("p", "quick__title");
    tt.setAttribute("data-i18n", "q_theme_title");
    tp.appendChild(tt);
    var grid = el("div", "quick-grid");
    grid.setAttribute("role", "group");
    grid.setAttribute("data-i18n-aria", "q_theme_title");
    var themeButtons = [];
    THEMES.forEach(function (th) {
      var b = el("button", "quick__item");
      b.type = "button";
      b.setAttribute("data-theme-id", th.id);
      b.setAttribute("aria-pressed", "false");
      var sw = el("span", "quick__swatch");
      sw.setAttribute("aria-hidden", "true");
      sw.style.setProperty("--sw-bg", th.bg);
      sw.style.setProperty("--sw-accent", th.accent);
      var nm = el("span");
      nm.textContent = th.name;
      b.appendChild(sw);
      b.appendChild(nm);
      b.addEventListener("click", function () { pickTheme(th.id); });
      grid.appendChild(b);
      themeButtons.push(b);
    });
    tp.appendChild(grid);
    td.appendChild(tp);

    // Language menu
    var ld = el("details", "quick quick--lang");
    var ls = el("summary", "quick__summary");
    ls.innerHTML = '<span class="quick__icon" aria-hidden="true"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><circle cx="8" cy="8" r="6.2"/><path d="M1.8 8h12.4M8 1.8c2.4 2.4 2.4 10 0 12.4M8 1.8c-2.4 2.4-2.4 10 0 12.4"/></svg></span><span class="quick__label" data-i18n="q_language"></span><span class="quick__value"></span><span class="quick__caret" aria-hidden="true"></span>';
    ld.appendChild(ls);
    var lp = el("div", "quick__panel");
    var lt = el("p", "quick__title");
    lt.setAttribute("data-i18n", "q_lang_title");
    lp.appendChild(lt);
    var list = el("div", "quick-list");
    list.setAttribute("role", "group");
    list.setAttribute("data-i18n-aria", "q_lang_title");
    var langButtons = [];
    LANGS.forEach(function (lg) {
      var b = el("button", "quick__item");
      b.type = "button";
      b.lang = lg.tag;
      b.setAttribute("data-lang", lg.code);
      b.setAttribute("aria-pressed", "false");
      var nm = el("span", "quick__lang-native");
      nm.textContent = lg.name;
      b.appendChild(nm);
      b.addEventListener("click", function () { pickLanguage(lg.code); });
      list.appendChild(b);
      langButtons.push(b);
    });
    lp.appendChild(list);
    ld.appendChild(lp);

    // Account area
    var aw = el("div", "quick quick--account");
    inner.appendChild(td);
    inner.appendChild(ld);
    inner.appendChild(aw);
    header.parentNode.insertBefore(bar, header.nextSibling);

    ui = {
      bar: bar, themeDetails: td, langDetails: ld, accountWrap: aw,
      themeSummary: ts, themeValue: byClass(ts, ".quick__value"), themeSwatch: byClass(ts, ".quick__swatch"),
      langSummary: ls, langValue: byClass(ls, ".quick__value"),
      themeButtons: themeButtons, langButtons: langButtons,
      accountSummary: null
    };
    wireDetails(td);
    wireDetails(ld);
    renderAccount();
  }

  function wireDetails(d) {
    d.addEventListener("toggle", function () {
      if (!d.open) return;
      document.querySelectorAll(".site-quick details[open]").forEach(function (o) {
        if (o !== d) o.open = false;
      });
    });
  }
  function closeAll() {
    document.querySelectorAll(".site-quick details[open]").forEach(function (d) { d.open = false; });
  }

  /* ---------- Theme ---------- */

  function applyTheme(id) {
    var th = themeById(id);
    var root = document.documentElement;
    if (th.id === "ristretto") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", th.id);
    var meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute("content", th.bg);
    if (!ui) return;
    ui.themeSwatch.style.setProperty("--sw-bg", th.bg);
    ui.themeSwatch.style.setProperty("--sw-accent", th.accent);
    ui.themeValue.textContent = th.name;
    ui.themeSummary.setAttribute("aria-label", t("q_theme_aria") + ": " + th.name);
    ui.themeButtons.forEach(function (b) {
      b.setAttribute("aria-pressed", b.getAttribute("data-theme-id") === th.id ? "true" : "false");
    });
  }
  function pickTheme(id) {
    var d = readDemo() || guestSeed();
    d.theme = themeById(id).id;
    writeDemo(d);
    applyTheme(d.theme);
    closeAll();
  }

  /* ---------- Language ---------- */

  function applyLanguage() {
    var code = currentLang();
    var lg = langByCode(code) || LANGS[0];
    var dict = I18N[code] || null;
    document.documentElement.lang = lg.tag;
    document.title = (dict && dict.title) || ORIG_TITLE;
    TEXT_NODES.forEach(function (e) {
      var tr = dict && dict[e.id];
      e.node.nodeValue = tr ? (e.lead + tr + e.trail) : e.orig;
    });
    if (!ui) return;
    ui.langValue.textContent = lg.name;
    ui.langSummary.setAttribute("aria-label", t("q_lang_aria") + ": " + lg.name);
    ui.langButtons.forEach(function (b) {
      b.setAttribute("aria-pressed", b.getAttribute("data-lang") === code ? "true" : "false");
    });
    translateQuick();
    ui.themeSummary.setAttribute("aria-label", t("q_theme_aria") + ": " + ui.themeValue.textContent);
  }
  function pickLanguage(code) {
    if (!langByCode(code)) return;
    try { localStorage.setItem(LANG_KEY, code); } catch (e) {}
    applyLanguage();
    closeAll();
  }
  function translateQuick() {
    if (!ui) return;
    ui.bar.querySelectorAll("[data-i18n]").forEach(function (n) {
      n.textContent = t(n.getAttribute("data-i18n"));
    });
    ui.bar.querySelectorAll("[data-i18n-aria]").forEach(function (n) {
      n.setAttribute("aria-label", t(n.getAttribute("data-i18n-aria")));
    });
    // The panel group aria labels are on .quick-grid / .quick-list.
    if (ui.accountSummary) {
      var name = ui.accountSummary.getAttribute("data-name") || "";
      ui.accountSummary.setAttribute("aria-label", t("q_account_aria") + (name ? ": " + name : ""));
    }
  }

  /* ---------- Account ---------- */

  function renderAccount() {
    if (!ui) return;
    var wrap = ui.accountWrap;
    wrap.innerHTML = "";
    ui.accountSummary = null;
    var st = signedInState();
    if (st) {
      var d = el("details", "quick");
      var s = el("summary", "quick__summary");
      s.setAttribute("data-name", st.account.name);
      var av = el("span", "quick__avatar");
      av.setAttribute("aria-hidden", "true");
      av.textContent = initials(st.account.name);
      var lb = el("span", "quick__label");
      lb.setAttribute("data-i18n", "q_account");
      var vl = el("span", "quick__value");
      vl.textContent = st.account.name;
      var cr = el("span", "quick__caret");
      cr.setAttribute("aria-hidden", "true");
      s.appendChild(av); s.appendChild(lb); s.appendChild(vl); s.appendChild(cr);
      d.appendChild(s);

      var p = el("div", "quick__panel");
      var me = el("div", "quick__me");
      var mn = el("div", "quick__me-name");
      mn.textContent = st.account.name;
      var mm = el("div", "quick__me-mail");
      mm.textContent = st.account.email;
      me.appendChild(mn); me.appendChild(mm);
      p.appendChild(me);

      var ac = el("div", "quick__actions");
      var link = el("a", "quick__link quick__link--primary");
      link.href = "app/account.html";
      link.target = "_blank";
      link.rel = "noopener";
      var lspan = el("span");
      lspan.setAttribute("data-i18n", "q_account_link");
      var arrow = el("span");
      arrow.setAttribute("aria-hidden", "true");
      arrow.textContent = "↗";
      link.appendChild(lspan); link.appendChild(arrow);
      var out = el("button", "quick__btn quick__btn--signout");
      out.type = "button";
      out.setAttribute("data-i18n", "q_signout");
      out.addEventListener("click", signOut);
      ac.appendChild(link); ac.appendChild(out);
      p.appendChild(ac);
      d.appendChild(p);
      wrap.appendChild(d);
      wireDetails(d);
      ui.accountSummary = s;
    } else {
      var a = el("a", "quick__summary quick__signin");
      a.href = "signin.html";
      a.setAttribute("data-i18n", "q_signin");
      wrap.appendChild(a);
    }
    translateQuick();
  }
  function signOut() {
    var d = readDemo() || seedDemo();
    d.account = null;
    d.signed_out = true;
    writeDemo(d);
    renderAccount();
    closeAll();
  }

  /* ---------- Global events + init ---------- */

  function init() {
    ORIG_TITLE = document.title;
    collectText();
    buildQuickbar();
    applyTheme(storedThemeId());
    applyLanguage();

    document.addEventListener("click", function (e) {
      if (!e.target || !e.target.closest || !e.target.closest(".quick")) closeAll();
    });
    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape") closeAll();
    });
    window.addEventListener("storage", function (e) {
      if (e.key === DEMO_KEY || e.key === null) {
        applyTheme(storedThemeId());
        renderAccount();
      } else if (e.key === LANG_KEY) {
        applyLanguage();
      }
    });
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
