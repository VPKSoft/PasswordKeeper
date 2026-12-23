---
sidebar_position: 6
---

# Miten salasanasi on suojattu

Salasanasi salataan laitteellasi ennen lähettämistä. Palvelin ei voi avata niitä, eikä voi myöskään palvelimesta huolehtiva pääkäyttäjä.

| Palvelin ja pääkäyttäjä voivat nähdä | Vain sinä ja ne, joille olet jakanut, voivat nähdä |
| --- | --- |
| Käyttäjätunnukset, näyttönimet ja roolit | Merkintöjesi nimet ja sisällön |
| Ryhmien nimet ja jäsenet | Kansioidesi nimet |
| Kuka voi käyttää mitäkin jaettua kansiota | Muistiinpanojen asetuksesi |
| Milloin ja kuinka paljon olet tallentanut ja milloin olet kirjautunut | |

**Kukaan ei voi nollata unohtunutta pääsalasanaa puolestasi**, ei edes pääkäyttäjä. Siksi saat [palautusavaimen](getting-started/your-account.md#your-keys), kun luot tilin.

## Roolit {#roles}

| Rooli | Mitä voi tehdä |
| --- | --- |
| Jäsen | Säilyttää salasanoja ja käyttää hänelle jaettuja kansioita |
| Hallinnoija | Lisäksi luoda jaettuja kansioita ja ryhmiä |
| Pääkäyttäjä | Kutsua käyttäjiä, poistaa heitä käytöstä ja hallita ryhmiä. Hänellä ei ole salasanoja |

Jos huolehdit palvelimesta, katso [Palvelimen asennus](admin/install-server.md).

## Salaus {#the-encryption}

- Merkintäsi, kansioiden nimet ja asetukset salataan [AES-256-GCM-SIV](https://en.wikipedia.org/wiki/AES-GCM-SIV)-salauksella.
- Avain muodostetaan pääsalasanastasi [Argon2id](https://en.wikipedia.org/wiki/Argon2)-toiminnolla, joka tekee arvaamisesta hidasta, sekä satunnaisesta tiliavaimesta. Pelkkä pääsalasana ei siis riitä, vaikka joku varastaisi tietokannan.
- Jakamisessa käytetään X25519:n ja ML-KEM-768:n yhdistelmää, joten tänään siepatun tiedon pitäisi pysyä turvassa myös tulevaisuuden kvanttitietokoneilta.
- Muutokset siihen, kuka voi käyttää jaettuja kansioita ja ryhmiä, allekirjoitetaan, joten palvelin ei voi lisätä ketään salaa.

Yksityiskohdat ovat englanninkielisessä [palvelinversion suunnitelmassa](https://github.com/VPKSoft/PasswordKeeper/blob/develop/docs/server-migration-plan.md).

## Yhteys {#the-connection}

Yhteys palvelimeen on aina salattu. Sovellus myös tarkistaa, että palvelin on oikea: joko varmenteen myöntäjän antamasta varmenteesta tai palvelimen koodista, jonka saat kutsussa tai pääkäyttäjältä. Jos palvelin vaihtuu, sovellus ei lähetä sille mitään, ennen kuin annat uuden koodin.

## Miltä se ei voi suojata {#what-it-cant-protect-from}

- **Laitteellasi oleva haittaohjelma** näkee saman kuin sinä, kun näkymä on auki. Pidä laite päivitettynä ja lukitse näkymä, kun poistut.
- **Henkilö, jolle olet jakanut,** voi muistaa tai kopioida salasanat. Vaihda ne, kun olet [poistanut jonkun](sharing.md#remove-someone).
- **Avainten katoaminen:** ilman pääsalasanaa ja palautusavainta kukaan ei voi avata salasanojasi.
