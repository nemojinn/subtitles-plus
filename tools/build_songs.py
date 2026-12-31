#!/usr/bin/env python3
"""Builds data/songs.txt, the name and artist of the songs on the radio.

  build_songs.py <catalog/music/resource.json of GTAVI-LocalizationPlus-Translations> <out>

That has them by the hash that the game knows them by, but often the way a file is called. So this tidies them up."""
import json, re, sys

KEEP = """AC/DC ABC TLC SZA U2 UGK MGMT T.I. JT B.G. B.B. LCD REO ZZ DJ J.B. HXG CA7RIEL ANOTR ARCA HEALTH PAWSA TSHA
RUPA KISS II YB YKNIECE XXXTENTACION YG SG NO11 M.I.A. E=MC2 DVNO OJ MJ BB DML DB TRDWFE IKYFL SM R FM VIP TGIF H TWO SA 2PAC T-VICE
CMD/CTRL TV 4EVA 712PM MØ N RCKSTRLIVING DNT CM HM BAND4BAND FTH""".split()
SMALL = "a an and at by de del des di du el en feat for from ft in la las le los of on or para que the to vs with y".split()
WORDS = {"DJPLATINUMD": "DJPlatinumd", "JAŸ-Z": "Jaÿ-Z", "D'ANGELO": "D'Angelo", "D'LEÓN": "D'León", "MCDONALD": "McDonald",
    "MCDANIEL": "McDaniel", "MCGREGOR": "McGregor", "MCRAE": "McRae", "GLORILLA": "GloRilla", "DOPENATION": "DopeNation",
    "PINKPANTHERESS": "PinkPantheress", "CAMELPHAT": "CamelPhat", "SOFAYGO": "SoFaygo", "WHOMADEWHO": "WhoMadeWho",
    "BLOODPOP®": "BloodPop", "BUNNAB": "BunnaB", "GENER8ION": "GENER8ION", "ROB49": "Rob49", "CA$H": "Ca$h",
    "REEK0": "Reek0", "LILJON": "Lil Jon", "DJZ": "DJz", "CLOWN": "Clown", "DR.": "Dr.", "JR.": "Jr.", "MR": "Mr",
    "LUUDADEEJAY": "LuuDaDeejay", "S.I": "S.I", "YOU'RE": "You're", "O'NEAL": "O'Neal", "LABELLE": "LaBelle", "B.I.G.": "B.I.G.", "AGAIN..": "again..", "4HERO": "4hero",
    "\"EL": "\"El", "AFROBEAT": "Afrobeat"}
# What a credit has run together or left something out of, and which names in it don't belong to the song.
ARTISTS = {
    "21 Savage / METROBOOMIN / FUTURE": "21 Savage, Metro Boomin & Future", "2PAC / TRICK DADDY": "Trick Daddy",
    "310BABII / BLUEFACE / TYGA / BLUEBUCKSCLAN / OHGEESY": "310babii, Blueface, Tyga, BlueBucksClan & OhGeesy",
    "5LAN FT. TONYMIX": "5lan ft. TonyMix", "ACE": "Ace", "ADDISON RAE": "Addison Rae", "ATMOSBLACK": "Atmos Blaq",
    "ALINEUMBER / KROL / TILLMANOSTENDARP": "Aline Umber, Krol & Tillman Ostendarp", "ANUELAA / HAZE": "Anuel AA & Haze",
    "ASHFORDANDSIMPSON": "Ashford & Simpson", "AXELRULAY / FARRUKO / ELALFA": "Axel Rulay, Farruko & El Alfa",
    "BADBADNOTGOOD / RANDYBRECKER": "BADBADNOTGOOD ft. Randy Brecker", "BANDA BLANCA": "Banda Blanca",
    "BIGTYMERS / JUVENILE / LIL WAYNE": "Big Tymers ft. Juvenile & Lil Wayne", "BLACK LOUNGE / MAXDEAN": "Black Lounge",
    "BLACK SABBATH / DIO": "Black Sabbath", "DIO / BLACK SABBATH": "Dio", "CALLE 13": "Calle 13", "CAPTAINANDTENNILLE": "Captain & Tennille",
    "CHAZ JANKEL / TODDTERJE": "Chaz Jankel", "CHIKCHIKCHIK": "!!! (Chk Chk Chk)", "CHIKCHIKCHIK / MEAHPACE": "!!! (Chk Chk Chk) ft. Meah Pace",
    "CHIMBALA / OMEGA / BONE": "Chimbala, Omega & Bone", "CIZA / THUKUTHELA / JAZZWORX": "Ciza, Thukuthela & Jazzworx",
    "CRIMEMOB / SPECIAL / LILSCRAPPY": "Crime Mob ft. Lil Scrappy", "CRISTINA CAMARGO / RAYMANG": "Cristina Camargo",
    "D'ANGELO / SLINGBAUM": "Slingbaum ft. D'Angelo", "DAMFUNK / JESSEJOHNSON": "Dām-Funk ft. Jesse Johnson",
    "DAVID LEE ROTH / VAN HALEN": "David Lee Roth", "VAN HALEN / DAVID LEE ROTH": "Van Halen", "DAVIDBANNER / LILFLIP": "David Banner ft. Lil' Flip",
    "DENZEL CURRY / 454 / DWNPLY": "Denzel Curry ft. 454", "DWNPLY / DENZEL CURRY": "DWNPLY ft. Denzel Curry",
    "DIGABLE PLANETS / KASSA OVERALL": "Digable Planets", "KASSA OVERALL / DIGABLE PLANETS": "Kassa Overall",
    "DJKHALED / LATTO / CITYGIRLS / SPECIAL / JT": "DJ Khaled ft. Latto & City Girls",
    "DJKHALED / TRICK DADDY / RICK ROSS / PITBULL": "DJ Khaled ft. Trick Daddy, Rick Ross & Pitbull", "DOMI / JDBECK": "Domi & JD Beck",
    "DOPENATION": "DopeNation", "ELALFA / ELCHERRYSCOM / CJ": "El Alfa, El Cherry Scom & CJ",
    "ELEMENTSOFLIFE / RAHSAANPATTERSON / CINDYMIZELLE / LOUIEVEGA": "Elements of Life ft. Rahsaan Patterson & Cindy Mizelle",
    "EPARAPO / DELESOSIMI / BAYAKA": "Eparapo ft. Dele Sosimi & Afla Sackey", "FLEETWOOD MAC / STEVIE NICKS / LINDSAYBUCKINGHAM": "Fleetwood Mac",
    "STEVIE NICKS / FLEETWOOD MAC": "Stevie Nicks", "STEVIE NICKS / TOM PETTY / THEHEARTBREAKERS / FLEETWOOD MAC": "Stevie Nicks ft. Tom Petty and the Heartbreakers",
    "FLOTSAMANDJETSAM": "Flotsam and Jetsam", "FOOD COURTS / ANDRE3000": "Food Courts & André 3000", "FCUKERS": "Fcukers",
    "FRED JESSE / FREDAGAIN / JESSERUTHERFORD": "Fred again.. & Jesse Rutherford", "FUTURE / METROBOOMIN": "Future & Metro Boomin",
    "GENESIS / PHIL COLLINS": "Genesis", "PHIL COLLINS / GENESIS": "Phil Collins",
    "GILLESPETERSON / HAVANACULTURABAND / 4HERO / DANAY / CARINA": "Gilles Peterson's Havana Cultura Band ft. Danay & Carina",
    "GLORIAESTEFANMIAMISOUNDMACHINE": "Gloria Estefan & Miami Sound Machine", "HALLANDOATES": "Hall & Oates", "HOLYGHOST": "Holy Ghost!",
    "JANACEK": "Janáček", "LUTOSLAWSKI": "Lutosławski", "JIMMYRODGERS": "Jimmy Rogers", "JOEARROYO / LAVERDAD": "Joe Arroyo y La Verdad",
    "JT / SPECIAL / CITYGIRLS": "JT", "JUSTICE / TAMEIMPALA / SZA / KINGGIZZARDANDTHELIZARDWIZARD": "Justice ft. Tame Impala, SZA, King Gizzard & the Lizard Wizard",
    "JUVENILE / SOULJASLIM": "Juvenile ft. Soulja Slim", "KAIDITATHAM / STROELLIOT": "Kaidi Tatham & Stro Elliot", "KELLYROWLAND": "Kelly Rowland",
    "LATINMAFIA / OMAR APOLLO": "Latin Mafia & Omar Apollo", "LEEPERRY / THEUPSETTERS": "Lee Perry & The Upsetters", "LIGHTNINSLIM": "Lightnin' Slim",
    "LILJON / EASTSIDEBOYZ / LILSCRAPPY": "Lil Jon & The East Side Boyz ft. Lil Scrappy", "LUISANTONIODIAZ / SOLBANDA": "Luis Antonio Díaz & Solbanda",
    "MAJORLAZER / DJSNAKE / M0": "Major Lazer & DJ Snake ft. MØ", "MAP.ACHE": "Map.ache", "MEMPHISMINNIE / LITTLEWALTER": "Memphis Minnie & Little Walter",
    "MICHAEL BIBI / KETTAMA / WUTANGCLAN": "Michael Bibi & Kettama", "NEMZZZ FT. TRAVIS SCOTT": "Nemzzz ft. Travis Scott",
    "MICHAELBRUN / JBALVIN / SAINTJHN / JPERRY / CHARLYBLACK": "Michaël Brun, J Balvin & Saint Jhn ft. J. Perry & Charly Black",
    "ORCHESTRALMANOUVRESINTHEDARK": "Orchestral Manoeuvres in the Dark", "ORQUESTAHARLOW / JUNIORGONZALEZ": "Orquesta Harlow ft. Junior González",
    "PAWSA / FASTEDDIE": "PAWSA", "RAMPA / DJLAG / PALMSTRAX": "Rampa, DJ Lag & Palms Trax", "ROBYN / CA7RIEL / PACOAMOROSO": "Robyn, CA7RIEL & Paco Amoroso",
    "REAL DIMEZ / DWNPLY / SPECIAL / DENZEL CURRY": "Real Dimez ft. DWNPLY", "REAL DIMEZ / SPECIAL": "Real Dimez", "RED 7": "Red 7",
    "ROYAYERSUBIQUITY / ROYAYERS / THUNDERCAT / KEITHOMMAS": "Roy Ayers Ubiquity", "SOULJABOY / FRENCHMONTANA": "Soulja Boy ft. French Montana",
    "STANLEY CLARKE / GEORGEDUKE": "Stanley Clarke & George Duke", "STANLEY CLARKE / YUSSEFDAYES / ROBERTGLASPER": "Stanley Clarke",
    "STING / THE POLICE": "Sting", "THE POLICE / STING": "The Police", "SLAYYYTER": "Slayyyter", "THE THE": "The The",
    "THEAGGROVATORS / LINVALTHOMPSONA / BUNNYLEE / PRINCEFATTY": "The Aggrovators ft. Linval Thompson", "THREE 6 MAFIA / PAULACAMPBELL / SPECIAL": "Three 6 Mafia ft. Paula Campbell",
    "TOM PETTY / THEHEARTBREAKERS": "Tom Petty and the Heartbreakers", "TPAIN / MIKE JONES": "T-Pain ft. Mike Jones", "TPAIN / YUNGJOC": "T-Pain ft. Yung Joc",
    "TRAVIS SCOTT / DRAKE": "Travis Scott ft. Drake", "TRAVIS SCOTT / PLAYBOI CARTI": "Travis Scott ft. Playboi Carti",
    "UNCLEWAFFLES / ROYALMUSIQ / OHPSAGE / PCEE / DJYBIZA": "Uncle Waffles ft. Royal MusiQ, Ohp Sage, Pcee & Djy Biza",
    "VENNA / YUSSEFDAYES / MARCOBERNARDIS / ROCCOPALLADINO": "Venna ft. Yussef Dayes, Marco Bernardis & Rocco Palladino",
    "WET LEG / THE DARE": "Wet Leg", "WYCLEFJEAN / LAURENHILL / MSLAURENHILL / CELIA CRUZ / JENIFUJITA": "Wyclef Jean ft. Lauryn Hill, Celia Cruz & Jeni Fujita",
    "YOUNG THUG / METROBOOMIN": "Young Thug ft. Metro Boomin", "ZARA LARSSON / PINKPANTHERESS": "Zara Larsson ft. PinkPantheress",
    "THE GHOSTBUSTERS": "The Ghostbusters", "DJ LAG & ROBOT BOII FT. KAMO MPHELA": "DJ Lag & Robot Boii ft. Kamo Mphela", "112": "112", "LANA DEL REY": "Lana Del Rey", "PETE \"EL CONDE\" RODRÍGUEZ": "Pete \"El Conde\" Rodríguez",
    "R DYDY": "R Dydy", "IZCO FT. REEK0 & S.I": "Izco ft. Reek0 & S.I", "WAX": "Wax", "KANO": "Kano", "KELE": "Kele", "YES": "Yes", "RON": "Ron",
    "CHARLI XCX": "Charli xcx", "JHAYCO": "Jhayco", "TOOL": "Tool", "JT MONEY FT. SOLÉ": "JT Money ft. Solé",
}
TITLES = {
    "AINT THE TIME": "Ain't the Time", "BEETHOVEN SYMPHONY SEVEN": "Symphony No. 7", "BUY U A DRANK": "Buy U a Drank", "DAMN IT FEELS GOOD": "Damn It Feels Good to Be a Gangsta",
    "DIMEZ FTH CLEAN": "FTH", "DIMEZ FTH DIRTY": "FTH", "DNT CM HM A DRNKN": "Don't Come Home A-Drinkin'", "FROM LONDON TO LAGOS BAYAKA": "From London to Lagos",
    "FUSE ONE SILK": "Silk", "GLAD TO KNOW YOU REMIX": "Glad to Know You (Remix)", "H TWO O": "H2O", "HIT EM UP": "Hit 'Em Up", "I": "I", "IM IN LUV": "I'm in Luv",
    "KNUCK IF YOU BUCK DSC": "Knuck If You Buck", "LIKE A PIMP DSC": "Like a Pimp", "MAGIC GOUYAD SIX": "Magic Gouyad 6", "MANGETOUT DARE REMIX": "Mangetout (The Dare Remix)",
    "ME AND MY CHAFFEUR": "Me and My Chauffeur", "MONEY DONT LIE": "Money Don't Lie", "MONEYS TOO TIGHT": "Money's Too Tight (to Mention)", "MYSERY": "Mysery",
    "REBELION": "Rebelión", "REBIRTH OF SLICK": "Rebirth of Slick (Cool Like Dat)", "REBIRTH OF SLICK DP": "Rebirth of Slick (Cool Like Dat)", "ROBYN SHOW ME LOVE": "Show Me Love",
    "Ragnampaiza Version": "Ragnampaiza", "SAMURAI SAMBA HOUSE MIX": "Samurai Samba (House Mix)", "SEEK AND DESTROY": "Seek & Destroy", "SEX BILLS BASS THRILLS": "Sex Bills, Bass Thrills",
    "IF THERE ARE HEALTH FOOD STORES": "If There Are Health Food Stores", "Bitch Im Me": "Bitch I'm Me",
    "SILK FREAK ME": "Freak Me", "SLOW MOTION DSC": "Slow Motion", "SLoPE VIP": "Slope (VIP)", "STILL BALLIN": "Still Ballin'", "STOP DRAGGIN MY HEART": "Stop Draggin' My Heart Around",
    "THE CHURCH REMIX": "The Church (Remix)", "THINK TWICE REMIX": "Think Twice (Remix)", "THREE HUNDRED BLACKOUT": "300 Blackout", "SIX FOUR FIVE": "645",
    "WALK SOFTLY ON THIS HEART": "Walk Softly on This Heart of Mine", "WE DONT NEED ANOTHER HERO": "We Don't Need Another Hero", "WHAT YOU WONT DO": "What You Won't Do for Love",
    "WHATS ON YOUR MIND": "What's on Your Mind (Pure Energy)", "WHEN YOURE HOT": "When You're Hot, You're Hot", "WHEN YOURE IN LOVE": "When You're in Love with a Beautiful Woman",
    "THANKS TO THE CATHOUSE": "Thanks to the Cathouse", "LOVE FROM THE SUN": "Love from the Sun", "CAPTAIN OF HER HEART": "The Captain of Her Heart",
    "SYMPHONYFM BACH MASSINBMINOR SANCTUS": "Mass in B Minor: Sanctus", "SYMPHONYFM BRAHMS SYMPHONYNO3 POCOALLEGRETTO": "Symphony No. 3: Poco allegretto",
    "SYMPHONYFM SCHUBERT ERLKONIG": "Erlkönig", "SymphonyFM Janacek SinfoniettaAllegro": "Sinfonietta: Allegretto", "SymphonyFM LUTOSLAWSKI Concerto Intrada Allegro": "Concerto for Orchestra: Intrada",
    "SymphonyFM Liszt LesPreludes": "Les préludes", "SymphonyFM Mahler SymphonyNo6 AllegroEnergico": "Symphony No. 6: Allegro energico",
    "SymphonyFM Prokofiev PianoConcertoNo2 Finale": "Piano Concerto No. 2: Finale", "SymphonyFM RAVEL LaValse": "La valse",
    "SymphonyFM Sibelius SymphonyNo5E Flat Major IIIAllegroMolto": "Symphony No. 5: Allegro molto", "Symphonyfm Tchaikovsky SymphonyNo5": "Symphony No. 5",
    "mozart sinfonia concertante": "Sinfonia concertante", "symphonyfm debussy nocturnesl91nocturnesfetes": "Nocturnes: Fêtes",
    "symphonyfm handel messiah i know that my redeemer": "Messiah: I Know That My Redeemer Liveth", "敢爱敢做": "Gan Ai Gan Zuo", "Vibin' With The Dimez": "Vibin' with the Dimez",
    "Sicily' Box": "Sicily's Box", "JACK AND DIANE": "Jack & Diane", "WISHING": "Wishing", "Shay'sana": "Shay'sana", "DJ Got Us Fallin' In Love": "DJ Got Us Fallin' in Love",
}


def word(w, first):
    """One word that is all in capitals, the way it's written."""
    m = re.match(r"^([(\"\[]*)(.*?)([)\",\].!?]*)$", w)
    before, core, after = m.groups()
    if core + after in WORDS:
        return before + WORDS[core + after]
    if core in WORDS:
        return before + WORDS[core] + after
    if core + after in KEEP or core in KEEP:
        return w
    if core.lower() in SMALL and not first:
        return before + core.lower() + after
    return before + "-".join(p[:1].upper() + p[1:].lower() for p in core.split("-")) + after


def nice(text):
    words = text.split()
    loud = lambda w: not any(c.islower() for c in w)
    if all(loud(w) for w in words):
        words = [word(w, i == 0 or words[i - 1][-1:] in ":(/&," or words[i - 1] == "FT.") for i, w in enumerate(words)]
        return " ".join(words).replace(" Ft. ", " ft. ")
    return text.replace("’", "'").replace(" feat. ", " ft. ")


songs = {}
for number, track in json.load(open(sys.argv[1], encoding="utf-8"))["tracks"].items():
    if not re.fullmatch("[0-9a-f]{8}", number.lower()):
        continue  # a scene, not a number
    title, artist = track["title"].rsplit(" — ", 1)
    artist = re.sub(r" \[Story [^\]]*\]$", "", artist)
    songs[number.lower()] = (TITLES.get(title) or nice(title), ARTISTS.get(artist) or nice(artist))
with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as out:
    out.write("# Subtitles Plus: the songs on GTA VI's radio.\n#\n"
              "# Each line is the number that the game has for a song, a tab, its name, a tab and the artist.\n")
    for number, (title, artist) in sorted(songs.items()):
        out.write(f"{number}\t{title}\t{artist}\n")
print(len(songs), "songs")
left = sorted({a for _, a in songs.values() if " / " in a})
print("still together:", left)
