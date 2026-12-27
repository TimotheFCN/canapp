/* Every text of the interface. English is the reference: a language that
   misses one does not compile.

   Write what a streaming app would: the usual word, no sentence under what is
   clear without it, and never a word for word translation. In French, the space
   inside « » and before ? and : is one that does not break. */

const minutes = (m: number) => (m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}`)

const en = {
  // Places
  home: 'Home', live: 'Live TV', films: 'Films', series: 'Series', search: 'Search', settings: 'Settings',

  // Everywhere
  back: 'Back', previous: 'Previous', next: 'Next', close: 'Close', cancel: 'Cancel', save: 'Save', change: 'Edit', remove: 'Remove', done: 'Done', continueSetup: 'Continue', retry: 'Try again',
  wrong: 'Something went wrong', wrongHint: 'Check your connection and try again.', notFound: 'Page not found', toHome: 'Back to Home',

  // Home
  keepWatching: 'Continue watching', onNow: 'On TV now', myList: 'My list', forYou: 'For you', because: (name: string) => `Because you watched ${name}`,
  popularFilms: 'Popular films', popularSeries: 'Popular series', newFilms: 'New films', newSeries: 'New series',
  platforms: 'Platforms', platform: 'Platform', seeAll: 'See all', reorder: 'Reorder', placeOf: (name: string, place: number, of: number) => `${name}, ${place} of ${of}`,
  emptyHome: 'Nothing to watch yet', emptyHomeHint: 'Add your TV subscription to get started.', emptyHomeOthers: 'The administrator hasn’t added a TV subscription yet.',

  // Films and series
  all: 'All', sortBy: 'Sort by', popular: 'Popular', recent: 'Newest', alphabetical: 'A–Z', nothingHere: 'No results',
  watch: 'Watch', resume: 'Resume', fromStart: 'Start over', more: 'More info', addToList: 'Add to my list', inList: 'In my list',
  minutes, left: (m: number) => `${minutes(m)} left`, age: (a: number) => (a ? `${a}+` : 'All ages'),
  directedBy: 'Director', cast: 'Cast', similar: 'You may also like',
  episodes: 'Episodes', season: (n: number) => (n === 0 ? 'Extras' : `Season ${n}`), episode: (n: number) => `Episode ${n}`, episodeShort: (season: number, n: number) => (season === 0 ? `extra ${n}` : `S${season} E${n}`), nextEpisode: 'Next episode', noEpisodes: 'Couldn’t load episodes',
  languageAndQuality: 'Language and quality', automatic: 'Auto', original: 'Original with subtitles', dubbed: 'Dubbed', severalLanguages: 'Multi-language', stereo: 'Stereo',
  otherVersion: 'Other version', nthVersion: (n: number) => `Version ${n}`, others: (n: number, quality = '') => `${n} more ${quality && `${quality} `}${n === 1 ? 'version' : 'versions'}`,

  // Live TV
  now: 'On now', tonight: 'Tonight', country: 'Country', africa: 'Africa', elsewhere: 'Other countries', channels: 'Channels', events: 'Events', favourites: 'Favourites', addFavourite: 'Add to favourites', removeFavourite: 'Remove from favourites',
  guide: 'TV guide', noGuide: 'No information', nothingTonight: 'No programmes tonight', noChannels: 'No channels', until: (time: string) => `until ${time}`,
  watchLive: 'Watch live',

  // Search
  searchHint: 'Title, actor, channel', nothing: (q: string) => `No results for “${q}”`, clear: 'Clear', recentSearches: 'Recent searches', onTv: 'On TV',

  // Player
  loading: 'Loading…', play: 'Play', pause: 'Pause', backTen: 'Back 10 seconds', forwardTen: 'Forward 10 seconds', position: 'Position', fullscreen: 'Full screen', leaveFullscreen: 'Exit full screen', mute: 'Mute', unmute: 'Unmute',
  quality: 'Quality', soundAndSubtitles: 'Audio and subtitles', sound: 'Audio', subtitles: 'Subtitles', off: 'Off', track: (n: number) => `Track ${n}`, purpose: { everything: '', forced: 'forced', hearing: 'SDH', described: 'audio description', commentary: 'commentary' },
  isLive: 'Live', toLive: 'Back to live', late: (time: string) => `${time} behind live`, nextProgramme: 'Next programme', channel: 'Channel', channelUp: 'Next channel', channelDown: 'Previous channel',
  busy: 'All your screens are in use', busyBy: (who: string) => `In use by ${who}. Stop watching on another screen to continue.`,
  unreachable: 'Currently unavailable', unreachableHint: 'Try again in a few moments.', noReplay: 'Replay unavailable',
  unsupported: 'Can’t play in this browser', unsupportedHint: 'Try another version or another device.', notPlayable: 'Subscription required', notPlayableHint: 'Add the subscription to watch this title.',

  // Profiles
  who: 'Who’s watching?', newProfile: 'Add profile', editProfile: 'Edit profile', switchProfile: 'Switch profile', removeProfile: 'Remove profile', removeProfileSure: 'Watch history and list will be deleted.', childProfile: 'Kids profile',
  name: 'Name', colour: 'Colour', languageLabel: 'Language',
  pin: 'PIN', pinOf: (name: string) => `${name}’s PIN`, newPin: 'New PIN', changePin: 'Change PIN', removePin: 'Remove PIN', wrongPin: 'Incorrect PIN.', forgottenPin: 'Forgot PIN?', on: 'On',
  hello: (name: string) => `Hello ${name}`, firstProfile: 'Create your profile.', firstOfProfiles: 'Create the first profile. You can add more later.',

  // Signing in
  welcome: 'Welcome to Canapp', setupHint: 'Create the administrator account.', createMine: 'Create account', signIn: 'Sign in',
  username: 'Username', password: 'Password', passwordHint: 'At least 8 characters', showPassword: 'Show password', hidePassword: 'Hide password',
  wrongPassword: 'Incorrect username or password.', wrongPasswordOnly: 'Incorrect password.', tooShort: 'The password must have at least 8 characters.', waitFor: (s: number) => `Too many attempts. Try again in ${s} s.`, confirmPassword: 'Confirm your password',
  withCode: 'Use a code', withPassword: 'Use a password', codeSteps: ['On a device that is already signed in, open Settings.', 'Choose “Connect a device”.', 'Enter this code.'],

  // Settings
  preferences: 'Preferences', account: 'Account', accountOf: (name: string) => `Account: ${name}`, changePassword: 'Change password', newPassword: 'New password', signOut: 'Sign out',
  devices: 'Devices', thisDevice: 'This device', lastSeen: (when: string) => `Active ${when}`, seenLately: 'Active recently', signOutDevice: 'Sign out', signOutDeviceSure: 'You’ll need to sign in again on this device.',
  connectDevice: 'Connect a device', connectDeviceHint: 'On the new device, choose “Use a code”.', code: 'Code', codeUnknown: 'Incorrect code.', connect: 'Connect', deviceConnected: 'Device connected',

  // Administration
  administration: 'Administration',
  subscriptions: 'TV subscriptions', subscriptionName: 'Name', addSubscription: 'Add subscription', addSubscriptionHint: 'Enter the details from your TV provider.', address: 'Server address', screens: 'Simultaneous screens', screensHint: 'Maximum allowed by your subscription', availableTo: 'Available to', everyone: 'Everyone', onlyFor: (name: string) => `${name} only`,
  reading: 'Updating…', justNow: 'just now', upToDate: (when: string) => `Updated ${when}`, refresh: 'Update now', failed: 'Update failed', fileOnly: 'Imported file, no playback', removeSubscriptionSure: 'Its channels, films and series will be removed.',
  descriptions: 'Posters and descriptions', descriptionsHint: 'Provided by TMDB, a free service.', connectDescriptions: 'Connect TMDB', descriptionsSteps: ['Sign in to TMDB or create a free account.', 'On the “API” page, request a personal key.', 'Paste the “API Key” below.'], openTmdb: 'Open TMDB', key: 'API key', keyKept: 'Leave blank to keep the current key.', keyRefused: 'Invalid key.',
  titlesLeft: (n: string) => `Updating (${n} left)`, titlesDone: 'Up to date', descriptionsFailing: 'TMDB isn’t responding', removeDescriptionsSure: 'Posters and descriptions will no longer be updated.',
  accounts: 'Accounts', addAccount: 'Add account', nameTaken: 'This username is not available.', accountType: 'Account type', administrator: 'Administrator', personalAccount: 'Personal', sharedAccount: 'Shared', sharedAccountLong: 'Shared (multiple profiles)', deviceCount: (n: number) => (n === 0 ? 'no devices' : n === 1 ? '1 device' : `${n} devices`),
  letShare: 'Convert to shared account', resetPassword: 'Reset password', resetPasswordHint: 'This account will be signed out on all devices.', removeAccount: 'Remove account', removeAccountSure: 'Its profiles and personal subscriptions will be deleted.',
}

export type Texts = typeof en

const fr: Texts = {
  // Places
  home: 'Accueil', live: 'En direct', films: 'Films', series: 'Séries', search: 'Recherche', settings: 'Réglages',

  // Everywhere
  back: 'Retour', previous: 'Précédent', next: 'Suivant', close: 'Fermer', cancel: 'Annuler', save: 'Enregistrer', change: 'Modifier', remove: 'Supprimer', done: 'Terminé', continueSetup: 'Continuer', retry: 'Réessayer',
  wrong: 'Une erreur est survenue', wrongHint: 'Vérifiez votre connexion et réessayez.', notFound: 'Page introuvable', toHome: 'Retour à l’accueil',

  // Home
  keepWatching: 'Reprendre la lecture', onNow: 'En ce moment à la TV', myList: 'Ma liste', forYou: 'Pour vous', because: (name) => `Parce que vous avez regardé ${name}`,
  popularFilms: 'Films populaires', popularSeries: 'Séries populaires', newFilms: 'Nouveaux films', newSeries: 'Nouvelles séries',
  platforms: 'Plateformes', platform: 'Plateforme', seeAll: 'Tout voir', reorder: 'Réorganiser', placeOf: (name, place, of) => `${name}, ${place} sur ${of}`,
  emptyHome: 'Aucun contenu pour le moment', emptyHomeHint: 'Ajoutez votre abonnement TV pour commencer.', emptyHomeOthers: 'L’administrateur n’a pas encore ajouté d’abonnement TV.',

  // Films and series
  all: 'Tout', sortBy: 'Trier par', popular: 'Populaires', recent: 'Nouveautés', alphabetical: 'A–Z', nothingHere: 'Aucun résultat',
  watch: 'Regarder', resume: 'Reprendre', fromStart: 'Depuis le début', more: 'Plus d’infos', addToList: 'Ajouter à ma liste', inList: 'Dans ma liste',
  minutes, left: (m) => `${minutes(m)} ${m === 1 ? 'restante' : 'restantes'}`, age: (a) => (a ? `-${a}` : 'Tous publics'),
  directedBy: 'De', cast: 'Avec', similar: 'Vous aimerez aussi',
  episodes: 'Épisodes', season: (n) => (n === 0 ? 'Bonus' : `Saison ${n}`), episode: (n) => `Épisode ${n}`, episodeShort: (season, n) => (season === 0 ? `bonus ${n}` : `S${season} É${n}`), nextEpisode: 'Épisode suivant', noEpisodes: 'Impossible de charger les épisodes',
  languageAndQuality: 'Langue et qualité', automatic: 'Auto', original: 'VO sous-titrée', dubbed: 'Version française', severalLanguages: 'Multilingue', stereo: 'Stéréo',
  otherVersion: 'Autre version', nthVersion: (n) => `Version ${n}`, others: (n, quality = '') => `${n} ${n === 1 ? 'autre version' : 'autres versions'}${quality && ` ${quality}`}`,

  // Live TV
  now: 'En ce moment', tonight: 'Ce soir', country: 'Pays', africa: 'Afrique', elsewhere: 'Autres pays', channels: 'Chaînes', events: 'Événements', favourites: 'Favoris', addFavourite: 'Ajouter aux favoris', removeFavourite: 'Retirer des favoris',
  guide: 'Guide TV', noGuide: 'Aucune information', nothingTonight: 'Aucun programme ce soir', noChannels: 'Aucune chaîne', until: (time) => `jusqu’à ${time}`,
  watchLive: 'Regarder en direct',

  // Search
  searchHint: 'Titre, acteur, chaîne', nothing: (q) => `Aucun résultat pour « ${q} »`, clear: 'Effacer', recentSearches: 'Recherches récentes', onTv: 'À la TV',

  // Player
  loading: 'Chargement…', play: 'Lecture', pause: 'Pause', backTen: 'Reculer de 10 secondes', forwardTen: 'Avancer de 10 secondes', position: 'Position', fullscreen: 'Plein écran', leaveFullscreen: 'Quitter le plein écran', mute: 'Couper le son', unmute: 'Activer le son',
  quality: 'Qualité', soundAndSubtitles: 'Audio et sous-titres', sound: 'Audio', subtitles: 'Sous-titres', off: 'Aucun', track: (n) => `Piste ${n}`, purpose: { everything: '', forced: 'forcés', hearing: 'malentendants', described: 'audiodescription', commentary: 'commentaires' },
  isLive: 'En direct', toLive: 'Retour au direct', late: (time) => `${time} de retard sur le direct`, nextProgramme: 'Programme suivant', channel: 'Chaîne', channelUp: 'Chaîne suivante', channelDown: 'Chaîne précédente',
  busy: 'Tous vos écrans sont utilisés', busyBy: (who) => `Utilisés par ${who}. Arrêtez la lecture sur un autre écran pour continuer.`,
  unreachable: 'Indisponible pour le moment', unreachableHint: 'Réessayez dans quelques instants.', noReplay: 'Replay indisponible',
  unsupported: 'Lecture impossible sur ce navigateur', unsupportedHint: 'Essayez une autre version ou un autre appareil.', notPlayable: 'Abonnement requis', notPlayableHint: 'Ajoutez l’abonnement pour regarder ce titre.',

  // Profiles
  who: 'Qui regarde ?', newProfile: 'Ajouter un profil', editProfile: 'Modifier le profil', switchProfile: 'Changer de profil', removeProfile: 'Supprimer le profil', removeProfileSure: 'L’historique et la liste seront supprimés.', childProfile: 'Profil enfant',
  name: 'Prénom', colour: 'Couleur', languageLabel: 'Langue',
  pin: 'Code PIN', pinOf: (name) => `Code PIN de ${name}`, newPin: 'Nouveau code PIN', changePin: 'Modifier le code PIN', removePin: 'Supprimer le code PIN', wrongPin: 'Code PIN incorrect.', forgottenPin: 'Code PIN oublié ?', on: 'Activé',
  hello: (name) => `Bonjour ${name}`, firstProfile: 'Créez votre profil.', firstOfProfiles: 'Créez le premier profil. Vous pourrez en ajouter d’autres.',

  // Signing in
  welcome: 'Bienvenue sur Canapp', setupHint: 'Créez le compte administrateur.', createMine: 'Créer le compte', signIn: 'Se connecter',
  username: 'Identifiant', password: 'Mot de passe', passwordHint: '8 caractères minimum', showPassword: 'Afficher le mot de passe', hidePassword: 'Masquer le mot de passe',
  wrongPassword: 'Identifiant ou mot de passe incorrect.', wrongPasswordOnly: 'Mot de passe incorrect.', tooShort: 'Le mot de passe doit contenir au moins 8 caractères.', waitFor: (s) => `Trop de tentatives. Réessayez dans ${s} s.`, confirmPassword: 'Confirmez votre mot de passe',
  withCode: 'Utiliser un code', withPassword: 'Utiliser un mot de passe', codeSteps: ['Sur un appareil déjà connecté, ouvrez les réglages.', 'Choisissez « Connecter un appareil ».', 'Saisissez ce code.'],

  // Settings
  preferences: 'Préférences', account: 'Compte', accountOf: (name) => `Compte : ${name}`, changePassword: 'Modifier le mot de passe', newPassword: 'Nouveau mot de passe', signOut: 'Se déconnecter',
  devices: 'Appareils', thisDevice: 'Cet appareil', lastSeen: (when) => `Actif ${when}`, seenLately: 'Actif récemment', signOutDevice: 'Déconnecter', signOutDeviceSure: 'Vous devrez vous reconnecter sur cet appareil.',
  connectDevice: 'Connecter un appareil', connectDeviceHint: 'Sur le nouvel appareil, choisissez « Utiliser un code ».', code: 'Code', codeUnknown: 'Code incorrect.', connect: 'Connecter', deviceConnected: 'Appareil connecté',

  // Administration
  administration: 'Administration',
  subscriptions: 'Abonnements TV', subscriptionName: 'Nom', addSubscription: 'Ajouter un abonnement', addSubscriptionHint: 'Saisissez les informations de votre fournisseur TV.', address: 'Adresse du serveur', screens: 'Écrans simultanés', screensHint: 'Maximum autorisé par votre abonnement', availableTo: 'Accessible à', everyone: 'Tout le monde', onlyFor: (name) => `Réservé à ${name}`,
  reading: 'Mise à jour…', justNow: 'à l’instant', upToDate: (when) => `Mis à jour ${when}`, refresh: 'Mettre à jour', failed: 'Échec de la mise à jour', fileOnly: 'Fichier importé, sans lecture', removeSubscriptionSure: 'Ses chaînes, films et séries seront supprimés.',
  descriptions: 'Affiches et descriptions', descriptionsHint: 'Fournies par TMDB, un service gratuit.', connectDescriptions: 'Connecter TMDB', descriptionsSteps: ['Connectez-vous à TMDB ou créez un compte gratuit.', 'Sur la page « API », demandez une clé personnelle.', 'Collez la « Clé d’API » ci-dessous.'], openTmdb: 'Ouvrir TMDB', key: 'Clé d’API', keyKept: 'Laissez vide pour conserver la clé actuelle.', keyRefused: 'Clé non valide.',
  titlesLeft: (n) => `Mise à jour (${n} en attente)`, titlesDone: 'À jour', descriptionsFailing: 'TMDB ne répond pas', removeDescriptionsSure: 'Les affiches et descriptions ne seront plus mises à jour.',
  accounts: 'Comptes', addAccount: 'Ajouter un compte', nameTaken: 'Cet identifiant n’est pas disponible.', accountType: 'Type de compte', administrator: 'Administrateur', personalAccount: 'Personnel', sharedAccount: 'Partagé', sharedAccountLong: 'Partagé (plusieurs profils)', deviceCount: (n) => (n === 0 ? 'aucun appareil' : n === 1 ? '1 appareil' : `${n} appareils`),
  letShare: 'Passer en compte partagé', resetPassword: 'Réinitialiser le mot de passe', resetPasswordHint: 'Ce compte sera déconnecté de tous ses appareils.', removeAccount: 'Supprimer le compte', removeAccountSure: 'Ses profils et ses abonnements personnels seront supprimés.',
}

/** Genres and kinds of channels. */
const names = {
  en: { action: 'Action', adventure: 'Adventure', animation: 'Animation', comedy: 'Comedy', crime: 'Crime', documentary: 'Documentaries', drama: 'Drama', family: 'Family', fantasy: 'Fantasy', history: 'History', horror: 'Horror', music: 'Music', mystery: 'Mystery', reality: 'Reality TV', romance: 'Romance', scifi: 'Sci-fi', show: 'Shows', sport: 'Sport', thriller: 'Thriller', war: 'War', western: 'Western', general: 'General', news: 'News', kids: 'Kids', movies: 'Films and series', entertainment: 'Entertainment', nonstop: '24/7', other: 'Other' },
  fr: { action: 'Action', adventure: 'Aventure', animation: 'Animation', comedy: 'Comédie', crime: 'Policier', documentary: 'Documentaires', drama: 'Drame', family: 'Famille', fantasy: 'Fantastique', history: 'Histoire', horror: 'Horreur', music: 'Musique', mystery: 'Mystère', reality: 'Téléréalité', romance: 'Romance', scifi: 'Science-fiction', show: 'Spectacles', sport: 'Sport', thriller: 'Thriller', war: 'Guerre', western: 'Western', general: 'Généralistes', news: 'Infos', kids: 'Enfants', movies: 'Cinéma et séries', entertainment: 'Divertissement', nonstop: 'En continu', other: 'Autres' },
}

/** The films, then the series of a genre, as the name of a row. */
const rows: Record<keyof typeof names, Record<string, [string, string]>> = {
  en: {
    action: ['Action films', 'Action series'], adventure: ['Adventure films', 'Adventure series'], animation: ['Animated films', 'Animated series'], comedy: ['Comedy films', 'Comedy series'], crime: ['Crime films', 'Crime series'], documentary: ['Documentaries', 'Documentary series'], drama: ['Drama films', 'Drama series'], family: ['Family films', 'Family series'], fantasy: ['Fantasy films', 'Fantasy series'], history: ['Historical films', 'Historical series'], horror: ['Horror films', 'Horror series'],
    music: ['Music films', 'Music series'], mystery: ['Mystery films', 'Mystery series'], reality: ['Reality TV', 'Reality TV'], romance: ['Romantic films', 'Romantic series'], scifi: ['Sci-fi films', 'Sci-fi series'], show: ['Stage shows', 'Stage shows'], sport: ['Sports films', 'Sports series'], thriller: ['Thrillers', 'Thriller series'], war: ['War films', 'War series'], western: ['Westerns', 'Western series'],
  },
  fr: {
    action: ['Films d’action', 'Séries d’action'], adventure: ['Films d’aventure', 'Séries d’aventure'], animation: ['Films d’animation', 'Séries d’animation'], comedy: ['Comédies', 'Séries comiques'], crime: ['Films policiers', 'Séries policières'], documentary: ['Documentaires', 'Séries documentaires'], drama: ['Drames', 'Séries dramatiques'], family: ['Films en famille', 'Séries en famille'], fantasy: ['Films fantastiques', 'Séries fantastiques'], history: ['Films historiques', 'Séries historiques'], horror: ['Films d’horreur', 'Séries d’horreur'],
    music: ['Films musicaux', 'Séries musicales'], mystery: ['Films à énigmes', 'Séries à énigmes'], reality: ['Téléréalité', 'Téléréalité'], romance: ['Films romantiques', 'Séries romantiques'], scifi: ['Films de science-fiction', 'Séries de science-fiction'], show: ['Spectacles', 'Spectacles'], sport: ['Films de sport', 'Séries sur le sport'], thriller: ['Thrillers', 'Séries à suspense'], war: ['Films de guerre', 'Séries de guerre'], western: ['Westerns', 'Séries western'],
  },
}

export const languages = { en, fr }
export type Language = keyof typeof languages
export const isLanguage = (l: string): l is Language => l in languages
export const deviceLanguage = (): Language => navigator.languages.map((l) => l.slice(0, 2)).find(isLanguage) ?? 'en'

const capital = (s: string, language: string) => s.charAt(0).toLocaleUpperCase(language) + s.slice(1)

/** What is spoken in films for a market, where that is not its own code. */
const TONGUES: Record<string, string> = {
  us: 'en', uk: 'en', latam: 'es', br: 'pt', at: 'de', jp: 'ja', kr: 'ko', cn: 'zh', al: 'sq', cz: 'cs', dk: 'da', ee: 'et', gr: 'el', il: 'he',
  rs: 'sr', se: 'sv', si: 'sl', ua: 'uk', ir: 'fa', pk: 'ur', vn: 'vi',
}
/** Where several are, or whose code means something else as a language. */
const MIXED = ['be', 'ch', 'ca', 'af', 'exyu', 'in']

/** Texts, names and times in one language. */
export function speak(language: Language) {
  // Alone, "en" is American: 08:45 PM.
  const locale = language === 'en' ? 'en-GB' : language
  const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' })
  const exact = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', second: '2-digit' })
  const regions = new Intl.DisplayNames(locale, { type: 'region' })
  const spoken = new Intl.DisplayNames(locale, { type: 'language' })
  const ago = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
  const date = new Intl.DateTimeFormat(locale, { weekday: 'short', day: 'numeric' })
  // Areas that are not countries, or not under their official code.
  const area: Record<string, () => string> = {
    uk: () => regions.of('GB')!, en: () => capital(spoken.of('en')!, language), ar: () => capital(spoken.of('ar')!, language),
    latam: () => regions.of('419')!, af: () => languages[language].africa, other: () => languages[language].elsewhere, exyu: () => 'Ex-Yu',
  }
  /** A day, from its midnight: "Yesterday", "Thu 24". */
  const day = (midnight: number) => {
    const days = Math.round((midnight * 1000 - new Date().setHours(0, 0, 0, 0)) / 86_400_000)
    return capital(Math.abs(days) < 2 ? ago.format(days, 'day') : date.format(midnight * 1000), language)
  }
  const market = (id: string) => area[id]?.() ?? regions.of(id.toUpperCase()) ?? id
  return {
    ...languages[language],
    language,
    day,
    genre: (id: string) => names[language][id as keyof (typeof names)['en']] ?? capital(id, language),
    /** Of a row: "Action films". */
    genreRow: (id: string, series: boolean) => rows[language][id]?.[series ? 1 : 0] ?? capital(id, language),
    market,
    /** The language of the films made for a market, or its name if there are several. */
    tongue: (id: string) => (MIXED.includes(id) ? market(id) : capital(spoken.of(TONGUES[id] ?? id) ?? id, language)),
    spoken: (code: string) => capital(spoken.of(code) ?? code, language),
    number: (n: number) => n.toLocaleString(locale),
    time: (seconds: number) => time.format(seconds * 1000),
    /** To the second, and with its day unless it is today: "Yesterday 20:45:12". */
    moment: (seconds: number) => {
      const midnight = new Date(seconds * 1000).setHours(0, 0, 0, 0)
      return [midnight !== new Date().setHours(0, 0, 0, 0) && day(midnight / 1000), exact.format(seconds * 1000)].filter(Boolean).join(' ')
    },
    /** Of a file: "9.9 Mbit/s". */
    rate: (kbps: number) => `${(kbps / 1000).toLocaleString(locale, { maximumFractionDigits: 1 })} Mbit/s`,
    ago: (seconds: number) => {
      const minutes = Math.round((seconds - Date.now() / 1000) / 60)
      if (minutes > -1) return languages[language].justNow
      if (minutes > -60) return ago.format(minutes, 'minute')
      return minutes > -1440 ? ago.format(Math.round(minutes / 60), 'hour') : ago.format(Math.round(minutes / 1440), 'day')
    },
  }
}

export type Speech = ReturnType<typeof speak>
