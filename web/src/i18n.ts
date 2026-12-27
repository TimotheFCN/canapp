/* Every text of the interface. English is the reference: a language that
   misses one does not compile. */

const en = {
  home: 'Home', live: 'Live TV', films: 'Films', series: 'Series', search: 'Search', settings: 'Settings',
  watch: 'Watch', resume: 'Continue', restart: 'Start over', more: 'More details', previous: 'Previous', next: 'Next', back: 'Back', close: 'Close', cancel: 'Cancel', save: 'Save', remove: 'Remove', retry: 'Try again',
  keepWatching: 'Continue watching', onNow: 'On TV now', myList: 'My list', addToList: 'Add to my list', inList: 'In my list', newFilms: 'New films', newSeries: 'New series', popularFilms: 'Popular films', popularSeries: 'Popular series', forYou: 'For you', because: (name: string) => `Because you watched ${name}`, platforms: 'Platforms', platform: 'Platform', seeAll: 'See all', reorder: 'Reorder', placeOf: (name: string, place: number, of: number) => `${name}, ${place} of ${of}`,
  filmsOf: (genre: string) => `Films: ${genre}`, seriesOf: (genre: string) => `Series: ${genre}`,
  all: 'All', popular: 'Popular', recent: 'Newest', alphabetical: 'A to Z', sortBy: 'Sort by', nothingHere: 'Nothing here',
  channels: 'Channels', events: 'Special events', eventsHint: 'These channels only broadcast during an event, such as a match or a concert.', country: 'Country', africa: 'Africa', favourites: 'Favourites', addFavourite: 'Add to favourites', removeFavourite: 'Remove from favourites',
  onTv: 'On TV', now: 'On now', tonight: 'Tonight', nothingTonight: 'Nothing announced for tonight', programmes: 'Programmes', watchLive: 'Watch live', fromStart: 'From the start', nextProgramme: 'Next programme', late: (time: string) => `${time} behind live`, quality: 'Quality', noReplay: 'This moment is not available', noReplayHint: 'Your TV provider did not keep it.',
  noGuide: 'No programme information', noChannels: 'No channel here', noChannelsHint: 'Choose another category or another country.',
  until: (time: string) => `until ${time}`,
  age: (a: number) => (a ? `${a}+` : 'All ages'),
  minutes: (m: number) => (m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}`),
  left: (time: string) => `${time} left`,
  directedBy: 'Directed by', cast: 'With', similar: 'You may also like',
  chooseVersion: 'Choose a version', automatic: 'Automatic', automaticHint: 'The best one for this screen',
  original: 'Original sound with subtitles', severalLanguages: 'Several languages', stereo: 'Stereo', unknownQuality: 'Unknown quality',
  episodes: 'Episodes', season: (n: number) => (n === 0 ? 'Extras' : `Season ${n}`), episode: (n: number) => `Episode ${n}`, noEpisodes: 'The episodes could not be loaded', nextEpisode: 'Next episode',
  searchHint: 'Film, series, actor, channel…', searchEmpty: 'What would you like to watch?', searchEmptyHint: 'Type a few letters of a name. Accents and spelling do not have to be exact.', nothing: (q: string) => `Nothing found for “${q}”`, nothingHint: 'Try with fewer words, or only the beginning of the name.', clear: 'Clear', recentSearches: 'Recent searches',
  who: 'Who is watching?', newProfile: 'New person', name: 'Name', colour: 'Colour', languageLabel: 'Language', profileCountry: 'Country of your TV channels', soundPreference: 'For foreign films', dubbed: 'Dubbed in my language', childProfile: 'Children’s profile', pin: 'PIN', pinOf: (name: string) => `${name}’s PIN`, newPin: 'New PIN', addPin: 'Add a PIN', changePin: 'Change the PIN', removePin: 'Remove the PIN', wrongPin: 'Wrong PIN.', forgottenPin: 'Forgotten PIN?', editProfile: 'Change my profile', switchProfile: 'Change person', removeProfile: 'Remove this person', removeProfileSure: 'This also removes what they watched and their list.', welcome: 'Welcome to Canapp', hello: (name: string) => `Hello ${name}`, welcomeAlone: 'A few choices, and it is ready. You can change them later.', welcomeShared: 'Several people use this account. Start with the first; the others can be added afterwards.', continueSetup: 'Continue', start: 'Start watching',
  setupHint: 'Create your account. It takes care of Canapp: the TV subscriptions, and the accounts of the others.', accountName: 'Account name', accountNameHint: 'Your first name, for example', passwordHint: 'At least 8 characters. Three words are easy to remember.', createMine: 'Create my account', showPassword: 'Show the password', hidePassword: 'Hide the password',
  signIn: 'Sign in', wrongPassword: 'This name and this password do not go together.', wrongPasswordOnly: 'This is not the right password.', tooShort: 'This password is too short: it needs at least 8 characters.', waitFor: (s: number) => `Too many wrong passwords. Try again in ${s} seconds.`, withCode: 'Sign in with a code', withCodeHint: 'No password to type: practical on a television.',
  codeTitle: 'Your code', codeSteps: ['On a phone or a computer that is already signed in, open the settings.', 'Choose “Connect a device”.', 'Type this code. This screen then continues by itself.'], withPassword: 'Use a password',
  passwordAgain: 'Your password, please', passwordAgainHint: 'To make sure that it is you.',
  devices: 'Connected devices', connectDevice: 'Connect a device', connectDeviceHint: 'On the new device, open Canapp and choose “Sign in with a code”. Then type its code here.', connectFor: (name: string) => `It will be signed in to the account ${name}.`, code: 'Code', codeUnknown: 'No device shows this code. Check the digits.', deviceConnected: 'The device is connected', connect: 'Connect', thisDevice: 'This device', lastSeen: (when: string) => `Last used ${when}`, seenLately: 'Used recently', signOutDevice: 'Sign out', signOutDeviceSure: 'This device will have to sign in again.',
  account: 'Account', accountOf: (name: string) => `This device uses the account ${name}.`, changePassword: 'Change the password', newPassword: 'New password', signOut: 'Sign out', done: 'Done',
  administration: 'Administration', administrationHint: 'Subscriptions, posters and accounts. The other accounts cannot see it.',
  accounts: 'Accounts', accountsHint: 'Everyone who uses Canapp signs in with an account: their own, or one they share with several profiles.', addAccount: 'Add an account', whoUses: 'Who will use it?', onePerson: 'One person', severalPeople: 'Several people, each with their profile', nameTaken: 'Another account already has this name.', administrator: 'Takes care of Canapp', personalAccount: 'One person', sharedAccount: 'Shared', deviceCount: (n: number) => (n === 0 ? 'no device' : n === 1 ? '1 device' : `${n} devices`), manage: 'Manage', giveNewPassword: 'Give a new password', giveNewPasswordHint: 'Its devices will have to sign in again.', letShare: 'Let several people use it', removeAccount: 'Remove the account', removeAccountSure: 'This also removes its profiles, with what they watched and their lists, and the subscriptions that were only for it.',
  subscriptions: 'TV subscriptions', addSubscription: 'Add a subscription', addSubscriptionHint: 'Your TV provider gave you an address, a username and a password. Canapp does not provide any content itself.', subscriptionName: 'Name of the subscription', subscriptionNameHint: 'As you want to call it', forWhom: 'For', everyone: 'Everyone', onlyFor: (name: string) => `Only for ${name}`, address: 'Address', username: 'Username', password: 'Password', screens: 'Screens at the same time', screensHint: 'How many your subscription allows. Canapp never uses more.', reading: 'Reading the catalogue…', upToDate: (when: string) => `Updated ${when}`, refresh: 'Update now', failed: 'The last update failed. The previous catalogue is still there.', fileOnly: 'Imported from a file: it can be browsed but not played.', removeSubscriptionSure: 'Its channels, films and series will disappear from Canapp.',
  descriptions: 'Posters and descriptions', descriptionsHint: 'They come from TMDB, a free service. It also helps Canapp recognise the same film in several versions.', connectDescriptions: 'Add posters and descriptions', descriptionsSteps: ['Create a free account on TMDB, or sign in.', 'On its “API” page, ask for a personal key. It is given at once.', 'Copy the “API key” or the “API Read Access Token” here.'], openTmdb: 'Open the TMDB page', key: 'Key', keyKept: 'Leave empty to keep the current key.', descriptionsLanguage: 'Language of titles and descriptions', keyRefused: 'TMDB does not accept this key. Check that all of it was copied.', titlesLeft: (n: string, many: boolean) => `${n} ${many ? 'titles' : 'title'} still to complete`, titlesDone: 'Every title is complete', descriptionsFailing: 'TMDB does not answer. Canapp will try again by itself.', change: 'Change', removeDescriptionsSure: 'Canapp will no longer ask TMDB about new titles. What it already knows disappears after a few months.',
  emptyHome: 'Nothing to watch yet', emptyHomeHint: 'Add your TV subscription to see your channels, films and series here.', emptyHomeOthers: 'The person who takes care of Canapp has not added a TV subscription yet.',
  wrong: 'Something went wrong', wrongHint: 'Check that this device is connected, then try again.', notFound: 'This page does not exist', toHome: 'Back to home',
  loading: 'Starting…', play: 'Play', pause: 'Pause', backTen: 'Back 10 seconds', forwardTen: 'Forward 10 seconds', fullscreen: 'Full screen', leaveFullscreen: 'Leave full screen', soundAndSubtitles: 'Sound and subtitles', sound: 'Sound', subtitles: 'Subtitles', none: 'None', track: (n: number) => `Track ${n}`, purpose: { everything: '', forced: 'forced', hearing: 'SDH', described: 'audio description', commentary: 'commentary' }, isLive: 'Live', toLive: 'Back to live', position: 'Position', muted: 'Sound is off', unmute: 'Turn the sound on', mute: 'Turn the sound off', channel: 'Channel', channelUp: 'Next channel', channelDown: 'Previous channel',
  busy: 'All your screens are in use', busyBy: (who: string) => `${who} is already watching. Stop there first, then try again.`, unreachable: 'This is not available right now', unreachableHint: 'Your TV provider did not answer. Try again in a moment, or choose something else.', unsupported: 'This browser cannot play it', unsupportedHint: 'Try with another version or another device.', notPlayable: 'No subscription for this title', notPlayableHint: 'It comes from an imported file. Add the subscription to watch it.',
}

export type Texts = typeof en

const fr: Texts = {
  home: 'Accueil', live: 'En direct', films: 'Films', series: 'Séries', search: 'Rechercher', settings: 'Réglages',
  watch: 'Regarder', resume: 'Reprendre', restart: 'Revoir du début', more: 'En savoir plus', previous: 'Précédent', next: 'Suivant', back: 'Retour', close: 'Fermer', cancel: 'Annuler', save: 'Enregistrer', remove: 'Supprimer', retry: 'Réessayer',
  keepWatching: 'Reprendre la lecture', onNow: 'En ce moment à la télé', myList: 'Ma liste', addToList: 'Ajouter à ma liste', inList: 'Dans ma liste', newFilms: 'Nouveaux films', newSeries: 'Nouvelles séries', popularFilms: 'Films du moment', popularSeries: 'Séries du moment', forYou: 'Pour vous', because: (name) => `Parce que vous avez regardé ${name}`, platforms: 'Plateformes', platform: 'Plateforme', seeAll: 'Tout voir', reorder: 'Réorganiser', placeOf: (name, place, of) => `${name}, ${place} sur ${of}`,
  filmsOf: (genre) => `Films : ${genre}`, seriesOf: (genre) => `Séries : ${genre}`,
  all: 'Tout', popular: 'Populaires', recent: 'Plus récents', alphabetical: 'De A à Z', sortBy: 'Trier par', nothingHere: 'Rien ici',
  channels: 'Chaînes', events: 'Événements', eventsHint: 'Ces chaînes ne diffusent que pendant un événement, comme un match ou un concert.', country: 'Pays', africa: 'Afrique', favourites: 'Favoris', addFavourite: 'Ajouter aux favoris', removeFavourite: 'Retirer des favoris',
  onTv: 'À la télé', now: 'En ce moment', tonight: 'Ce soir', nothingTonight: 'Pas encore de programme pour ce soir', programmes: 'Programmes', watchLive: 'Regarder en direct', fromStart: 'Depuis le début', nextProgramme: 'Programme suivant', late: (time) => `${time} de retard sur le direct`, quality: 'Qualité', noReplay: 'Ce passage est indisponible', noReplayHint: 'Votre fournisseur ne l’a pas conservé.',
  noGuide: 'Pas d’information sur le programme', noChannels: 'Aucune chaîne ici', noChannelsHint: 'Choisissez une autre catégorie ou un autre pays.',
  until: (time) => `jusqu’à ${time}`,
  age: (a) => (a ? `-${a}` : 'Tous publics'),
  minutes: (m) => (m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, '0')}`),
  left: (time) => `encore ${time}`,
  directedBy: 'De', cast: 'Avec', similar: 'Vous aimerez aussi',
  chooseVersion: 'Choisir la version', automatic: 'Automatique', automaticHint: 'La meilleure pour cet écran',
  original: 'Version originale sous-titrée', severalLanguages: 'Plusieurs langues', stereo: 'Stéréo', unknownQuality: 'Qualité inconnue',
  episodes: 'Épisodes', season: (n) => (n === 0 ? 'Bonus' : `Saison ${n}`), episode: (n) => `Épisode ${n}`, noEpisodes: 'Impossible de charger les épisodes', nextEpisode: 'Épisode suivant',
  searchHint: 'Film, série, acteur, chaîne…', searchEmpty: 'Que voulez-vous regarder ?', searchEmptyHint: 'Tapez quelques lettres du nom. Les accents et l’orthographe n’ont pas besoin d’être exacts.', nothing: (q) => `Aucun résultat pour « ${q} »`, nothingHint: 'Essayez avec moins de mots, ou seulement le début du nom.', clear: 'Effacer', recentSearches: 'Recherches récentes',
  who: 'Qui regarde ?', newProfile: 'Nouvelle personne', name: 'Prénom', colour: 'Couleur', languageLabel: 'Langue', profileCountry: 'Pays de vos chaînes de télé', soundPreference: 'Pour les films étrangers', dubbed: 'Doublés dans ma langue', childProfile: 'Profil enfant', pin: 'Code PIN', pinOf: (name) => `Code PIN de ${name}`, newPin: 'Nouveau code PIN', addPin: 'Ajouter un code PIN', changePin: 'Changer le code PIN', removePin: 'Supprimer le code PIN', wrongPin: 'Code PIN incorrect.', forgottenPin: 'Code PIN oublié ?', editProfile: 'Modifier mon profil', switchProfile: 'Changer de personne', removeProfile: 'Supprimer cette personne', removeProfileSure: 'Cela supprime aussi ce qu’elle a regardé et sa liste.', welcome: 'Bienvenue dans Canapp', hello: (name) => `Bonjour ${name}`, welcomeAlone: 'Quelques choix, et c’est prêt. Vous pourrez les changer plus tard.', welcomeShared: 'Plusieurs personnes utilisent ce compte. Commencez par la première ; vous ajouterez les autres ensuite.', continueSetup: 'Continuer', start: 'Commencer à regarder',
  setupHint: 'Créez votre compte. C’est lui qui s’occupe de Canapp : les abonnements télé, et les comptes des autres.', accountName: 'Nom du compte', accountNameHint: 'Votre prénom, par exemple', passwordHint: 'Au moins 8 caractères. Trois mots se retiennent facilement.', createMine: 'Créer mon compte', showPassword: 'Afficher le mot de passe', hidePassword: 'Masquer le mot de passe',
  signIn: 'Se connecter', wrongPassword: 'Ce nom et ce mot de passe ne vont pas ensemble.', wrongPasswordOnly: 'Ce n’est pas le bon mot de passe.', tooShort: 'Ce mot de passe est trop court : il faut au moins 8 caractères.', waitFor: (s) => `Trop de mots de passe incorrects. Réessayez dans ${s} secondes.`, withCode: 'Se connecter avec un code', withCodeHint: 'Aucun mot de passe à taper : pratique sur une télévision.',
  codeTitle: 'Votre code', codeSteps: ['Sur un téléphone ou un ordinateur déjà connecté, ouvrez les réglages.', 'Choisissez « Connecter un appareil ».', 'Tapez ce code. Cet écran continue ensuite tout seul.'], withPassword: 'Utiliser un mot de passe',
  passwordAgain: 'Votre mot de passe', passwordAgainHint: 'Pour vérifier que c’est bien vous.',
  devices: 'Appareils connectés', connectDevice: 'Connecter un appareil', connectDeviceHint: 'Sur le nouvel appareil, ouvrez Canapp et choisissez « Se connecter avec un code ». Tapez ensuite son code ici.', connectFor: (name) => `Il sera connecté au compte ${name}.`, code: 'Code', codeUnknown: 'Aucun appareil n’affiche ce code. Vérifiez les chiffres.', deviceConnected: 'L’appareil est connecté', connect: 'Connecter', thisDevice: 'Cet appareil', lastSeen: (when) => `Utilisé ${when}`, seenLately: 'Utilisé récemment', signOutDevice: 'Déconnecter', signOutDeviceSure: 'Cet appareil devra se connecter à nouveau.',
  account: 'Compte', accountOf: (name) => `Cet appareil utilise le compte ${name}.`, changePassword: 'Changer le mot de passe', newPassword: 'Nouveau mot de passe', signOut: 'Se déconnecter', done: 'Terminé',
  administration: 'Administration', administrationHint: 'Abonnements, affiches et comptes. Les autres comptes n’y ont pas accès.',
  accounts: 'Comptes', accountsHint: 'Chacun se connecte à Canapp avec un compte : le sien, ou un compte partagé avec plusieurs profils.', addAccount: 'Ajouter un compte', whoUses: 'Qui va l’utiliser ?', onePerson: 'Une seule personne', severalPeople: 'Plusieurs personnes, chacune avec son profil', nameTaken: 'Un autre compte porte déjà ce nom.', administrator: 'Gère Canapp', personalAccount: 'Une personne', sharedAccount: 'Partagé', deviceCount: (n) => (n === 0 ? 'aucun appareil' : n === 1 ? '1 appareil' : `${n} appareils`), manage: 'Gérer', giveNewPassword: 'Donner un nouveau mot de passe', giveNewPasswordHint: 'Ses appareils devront se connecter à nouveau.', letShare: 'Permettre à plusieurs personnes de l’utiliser', removeAccount: 'Supprimer le compte', removeAccountSure: 'Cela supprime aussi ses profils, avec ce qu’ils ont regardé et leurs listes, et les abonnements qui lui étaient réservés.',
  subscriptions: 'Abonnements télé', addSubscription: 'Ajouter un abonnement', addSubscriptionHint: 'Votre fournisseur vous a donné une adresse, un identifiant et un mot de passe. Canapp ne fournit aucun contenu.', subscriptionName: 'Nom de l’abonnement', subscriptionNameHint: 'Celui que vous voulez', forWhom: 'Pour', everyone: 'Tout le monde', onlyFor: (name) => `Seulement pour ${name}`, address: 'Adresse', username: 'Identifiant', password: 'Mot de passe', screens: 'Écrans en même temps', screensHint: 'Le nombre autorisé par votre abonnement. Canapp ne le dépasse jamais.', reading: 'Lecture du catalogue…', upToDate: (when) => `Mis à jour ${when}`, refresh: 'Mettre à jour', failed: 'La dernière mise à jour a échoué. Le catalogue précédent est toujours là.', fileOnly: 'Importé depuis un fichier : on peut le parcourir mais pas le lire.', removeSubscriptionSure: 'Ses chaînes, films et séries disparaîtront de Canapp.',
  descriptions: 'Affiches et descriptions', descriptionsHint: 'Elles viennent de TMDB, un service gratuit. Il aide aussi Canapp à reconnaître un même film en plusieurs versions.', connectDescriptions: 'Ajouter les affiches et descriptions', descriptionsSteps: ['Créez un compte gratuit sur TMDB, ou connectez-vous.', 'Sur sa page « API », demandez une clé personnelle. Elle est donnée tout de suite.', 'Copiez ici la « Clé d’API » ou le « Jeton d’accès en lecture à l’API ».'], openTmdb: 'Ouvrir la page de TMDB', key: 'Clé', keyKept: 'Laissez vide pour garder la clé actuelle.', descriptionsLanguage: 'Langue des titres et des descriptions', keyRefused: 'TMDB n’accepte pas cette clé. Vérifiez qu’elle a été copiée en entier.', titlesLeft: (n, many) => `Encore ${n} ${many ? 'titres' : 'titre'} à compléter`, titlesDone: 'Tous les titres sont complétés', descriptionsFailing: 'TMDB ne répond pas. Canapp réessaiera tout seul.', change: 'Modifier', removeDescriptionsSure: 'Canapp ne demandera plus rien à TMDB pour les nouveaux titres. Ce qu’il sait déjà disparaît après quelques mois.',
  emptyHome: 'Rien à regarder pour l’instant', emptyHomeHint: 'Ajoutez votre abonnement télé pour voir ici vos chaînes, vos films et vos séries.', emptyHomeOthers: 'La personne qui s’occupe de Canapp n’a pas encore ajouté d’abonnement télé.',
  wrong: 'Un problème est survenu', wrongHint: 'Vérifiez que cet appareil est connecté, puis réessayez.', notFound: 'Cette page n’existe pas', toHome: 'Retour à l’accueil',
  loading: 'Démarrage…', play: 'Lecture', pause: 'Pause', backTen: 'Reculer de 10 secondes', forwardTen: 'Avancer de 10 secondes', fullscreen: 'Plein écran', leaveFullscreen: 'Quitter le plein écran', soundAndSubtitles: 'Son et sous-titres', sound: 'Son', subtitles: 'Sous-titres', none: 'Aucun', track: (n) => `Piste ${n}`, purpose: { everything: '', forced: 'forcés', hearing: 'malentendants', described: 'audiodescription', commentary: 'commentaires' }, isLive: 'En direct', toLive: 'Revenir au direct', position: 'Position', muted: 'Le son est coupé', unmute: 'Remettre le son', mute: 'Couper le son', channel: 'Chaîne', channelUp: 'Chaîne suivante', channelDown: 'Chaîne précédente',
  busy: 'Tous vos écrans sont utilisés', busyBy: (who) => `${who} regarde déjà. Arrêtez d’abord la lecture là-bas, puis réessayez.`, unreachable: 'Indisponible pour le moment', unreachableHint: 'Votre fournisseur ne répond pas. Réessayez dans un instant, ou choisissez autre chose.', unsupported: 'Ce navigateur ne peut pas le lire', unsupportedHint: 'Essayez une autre version ou un autre appareil.', notPlayable: 'Pas d’abonnement pour ce titre', notPlayableHint: 'Il vient d’un fichier importé. Ajoutez l’abonnement pour le regarder.',
}

const names = {
  en: { action: 'action', adventure: 'adventure', animation: 'animation', comedy: 'comedy', crime: 'crime', documentary: 'documentaries', drama: 'drama', family: 'family', fantasy: 'fantasy', history: 'history', horror: 'horror', music: 'music', mystery: 'mystery', reality: 'reality TV', romance: 'romance', scifi: 'science fiction', show: 'shows and theatre', sport: 'sport', thriller: 'thriller', war: 'war', western: 'western', general: 'general', news: 'news', kids: 'kids', movies: 'films and series', entertainment: 'entertainment', nonstop: 'non-stop', other: 'others' },
  fr: { action: 'action', adventure: 'aventure', animation: 'animation', comedy: 'comédie', crime: 'policier', documentary: 'documentaires', drama: 'drame', family: 'famille', fantasy: 'fantastique', history: 'histoire', horror: 'horreur', music: 'musique', mystery: 'mystère', reality: 'téléréalité', romance: 'romance', scifi: 'science-fiction', show: 'spectacles', sport: 'sport', thriller: 'thriller', war: 'guerre', western: 'western', general: 'généralistes', news: 'infos', kids: 'enfants', movies: 'films et séries', entertainment: 'divertissement', nonstop: 'en continu', other: 'autres' },
}

export const languages = { en, fr }
export type Language = keyof typeof languages
export const isLanguage = (l: string): l is Language => l in languages
export const deviceLanguage = (): Language => navigator.languages.map((l) => l.slice(0, 2)).find(isLanguage) ?? 'en'

const capital = (s: string, language: string) => s.charAt(0).toLocaleUpperCase(language) + s.slice(1)

/** Texts, names and times in one language. */
export function speak(language: Language) {
  const time = new Intl.DateTimeFormat(language, { hour: '2-digit', minute: '2-digit' })
  const exact = new Intl.DateTimeFormat(language, { hour: '2-digit', minute: '2-digit', second: '2-digit' })
  const regions = new Intl.DisplayNames(language, { type: 'region' })
  const spoken = new Intl.DisplayNames(language, { type: 'language' })
  const ago = new Intl.RelativeTimeFormat(language, { numeric: 'auto' })
  const date = new Intl.DateTimeFormat(language, { weekday: 'short', day: 'numeric' })
  // Areas that are not countries, or not under their official code.
  const area: Record<string, () => string> = {
    uk: () => regions.of('GB')!, en: () => capital(spoken.of('en')!, language), ar: () => capital(spoken.of('ar')!, language),
    latam: () => regions.of('419')!, af: () => languages[language].africa, exyu: () => 'Ex-Yu',
  }
  /** A day, from its midnight: "Yesterday", "Thu 24". */
  const day = (midnight: number) => {
    const days = Math.round((midnight * 1000 - new Date().setHours(0, 0, 0, 0)) / 86_400_000)
    return capital(Math.abs(days) < 2 ? ago.format(days, 'day') : date.format(midnight * 1000), language)
  }
  return {
    ...languages[language],
    language,
    day,
    genre: (id: string) => names[language][id as keyof typeof en & keyof (typeof names)['en']] ?? id,
    Genre: (id: string) => capital(names[language][id as keyof (typeof names)['en']] ?? id, language),
    market: (id: string) => area[id]?.() ?? regions.of(id.toUpperCase()) ?? id,
    spoken: (code: string) => capital(spoken.of(code) ?? code, language),
    number: (n: number) => n.toLocaleString(language),
    time: (seconds: number) => time.format(seconds * 1000),
    /** To the second, and with its day unless it is today: "Yesterday 20:45:12". */
    moment: (seconds: number) => {
      const midnight = new Date(seconds * 1000).setHours(0, 0, 0, 0)
      return [midnight !== new Date().setHours(0, 0, 0, 0) && day(midnight / 1000), exact.format(seconds * 1000)].filter(Boolean).join(' ')
    },
    /** Of a file: "9.9 Mbit/s". */
    rate: (kbps: number) => `${(kbps / 1000).toLocaleString(language, { maximumFractionDigits: 1 })} Mbit/s`,
    ago: (seconds: number) => {
      const minutes = Math.round((seconds - Date.now() / 1000) / 60)
      if (minutes > -60) return ago.format(minutes, 'minute')
      return minutes > -1440 ? ago.format(Math.round(minutes / 60), 'hour') : ago.format(Math.round(minutes / 1440), 'day')
    },
  }
}

export type Speech = ReturnType<typeof speak>
