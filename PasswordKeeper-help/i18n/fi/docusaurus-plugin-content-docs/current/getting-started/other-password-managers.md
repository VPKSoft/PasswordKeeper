---
sidebar_position: 4
---

# Tuonti toisesta salasanojen hallintaohjelmasta

Tuonti muista salasanojen hallintaohjelmista tarvitsee sovelluksen version 1.3.0 tai uudemman. Se on tehty tiedostomuotojen kuvausten perusteella, eikä sitä ole vielä kokeiltu oikeista ohjelmista viedyillä tiedostoilla. [Kerro meille](https://github.com/VPKSoft/PasswordKeeper/issues), jos jokin ei tule oikein, mutta älä koskaan lähetä vietyä tiedostoa tai mitään salaista siitä.

1. Vie salasanasi toisesta ohjelmasta tiedostoon. Alla oleva taulukko kertoo, minkä muodon valitset.
2. Kirjaudu PasswordKeeperiin ja valitse **Tiedosto > Tuo tiedosto**.
3. Valitse tiedosto. Sovellus tunnistaa itse, mistä ohjelmasta se on. Tiedostolla ei ole salasanaa.
4. Sovellus vertaa tulosta tiedostoon ja kertoo, jos jotain ei voitu tuoda.
5. Tarkista, että kaikki on tallessa, ja poista tiedosto.

:::warning

Näitä tiedostoja ei ole salattu. Kuka tahansa tiedoston saava voi lukea kaikki salasanasi. Älä lähetä sitä sähköpostilla tai säilytä sitä pilvipalvelussa, ja poista se myös roskakorista.

:::

## Vietävän tiedoston muoto {#formats}

| Ohjelma | Tiedosto |
| --- | --- |
| Bitwarden | `.json` tai `.csv`. Ei salattu tai salasanalla suojattu `.json` |
| 1Password | `.1pux` tai `.csv`, jossa on vain kirjautumistiedot ja salasanat |
| LastPass | `.csv` |
| KeePass 2 | KeePass XML (2.x) |
| KeePassXC | XML tai `.csv`, jossa ei ole itse lisäämiäsi kenttiä |
| Dashlane | `.zip` tai sen sisältämät `.csv`-tiedostot |
| NordPass | `.csv` |
| Proton Pass | `.zip` ilman salausta tai `.csv`, jossa ei ole itse lisäämiäsi kenttiä |
| Chrome, Edge ja muut Chromiumiin perustuvat selaimet | `.csv` |
| Firefox | `.csv` |
| Applen Salasanat ja Safari | `.csv` |

Jos muotoja on kaksi, ensimmäisessä on enemmän tietojasi.

## Mitä tuodaan {#what-is-imported}

- Kirjautumistiedot, kertakäyttökoodit, muistiinpanot, maksukortit, SSH-avaimet ja osoitteet. Tiedosta, jolla ei ole omaa kenttää PasswordKeeperissä, tulee kenttä, jota voit [muuttaa tai jonka voit poistaa](../using/entries.md).
- Kansioista, holveista ja luokista tulee omia kansioitasi. Toisen kansion sisällä olevasta kansiosta tulee kansio, jonka nimi on esimerkiksi `Työ/Posti`. Merkinnät, joilla ei ole kansiota, tulevat kansioon **Yleiset**.
- Selainlaajennus voi täyttää kirjautumistiedot niiden sivustoilla. Jos osoitteen alussa on `http://`, tiedot täytetään vain sivuston salatuilla `https://`-sivuilla, ellet lisää osoitetta itse.
- Avainkoodit tulevat vain Bitwardenin `.json`-tiedostosta ja KeePassXC:n XML-tiedostosta. Kaikkia niistä ei voi käyttää PasswordKeeperissä, ja sovellus kertoo, missä merkinnöissä sellainen oli. Luo näille sivustoille uusi avainkoodi ennen kuin lopetat toisen ohjelman käytön.

Näitä ei tuoda: liitetiedostot, aiemmat salasanat, suosikit ja roskakorissa olevat kohteet.

Voit tuoda saman tiedoston uudelleen, ja jo palvelimella olevat merkinnät ohitetaan. Tuonnin jälkeen muutettua tai siirrettyä merkintää ei tunnisteta, vaan se lisätään uudelleen.
