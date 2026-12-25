---
sidebar_position: 4
---

# Kirjautumistietojen täyttäminen selaimessa

:::note

Laajennusta ei voi vielä asentaa selainten kaupoista. Se tarvitsee sovelluksen version 1.1.0 tai uudemman: aiemmissa ei ole **Työkalut**-valikossa kohtaa **Selaimet**. Kukaan ei ole kokeillut sitä macOS:llä eikä Linuxissa Snap- tai Flatpak-pakettina asennetussa selaimessa.

:::

Laajennus täyttää käyttäjänimen, salasanan ja kertakäyttökoodin verkkosivuille. Se saa ne samalla tietokoneella olevasta PasswordKeeper-sovelluksesta, joten sovelluksen on oltava auki ja lukitsematta. Laajennus toimii Chromessa, Edgessä ja muissa Chromiumiin perustuvissa selaimissa sekä Firefoxin versiossa 140 ja uudemmissa.

## Yhdistä selain {#connect-a-browser}

1. Asenna laajennus selaimeen.
2. Valitse sovelluksessa **Työkalut > Selaimet** ja ota käyttöön **Salli selainlaajennuksen yhdistää**.
3. Napsauta laajennusta selaimessa ja valitse **Yhdistä**.
4. Sovellus näyttää koodin. Jos laajennus näyttää saman koodin, valitse sovelluksessa **Hyväksy**.

Älä koskaan hyväksy selainta, jos et itse pyytänyt sitä.

Jos otat myöhemmin käyttöön toisen selaimen, poista yhteys käytöstä ja ota se uudelleen käyttöön kohdassa **Työkalut > Selaimet**, jotta sovellus löytää uuden selaimen.

## Valitse kirjautumistiedon sivustot {#choose-the-sites-of-a-login}

Kirjautumistietoa tarjotaan vain sivustoilla, jotka olet lisännyt siihen. Muokkaa merkintää ja lisää osoite kohtaan **Sivustot selaimille**. Jos merkinnän kohdassa **Toimialue** on osoite, sen lisäämiseen on painike. Tämä on tehtävä kerran jokaiselle kirjautumistiedolle, joka on luotu aiemmalla versiolla.

- `example.com` tarkoittaa myös osoitetta `www.example.com`, mutta ei muita sen alla olevia osoitteita. Jos haluat nekin, valitse **Myös alitoimialueilla**.
- Vain salatut sivut (HTTPS) täytetään. Jos oman verkkosi laitteessa ei ole salausta, kirjoita osoitteen eteen `http://`.

## Täytä kirjautumistieto {#fill-in-a-login}

1. Avaa sivu, jolla kirjaudut, ja napsauta laajennusta tai paina **Alt+Shift+K**.
2. Valitse kirjautumistieto. Jos salasana kysytään vasta seuraavalla sivulla, tee siellä samoin.
3. Jos kirjautumistiedossa on kertakäyttökoodit, valitse **Koodi**, kun sivu pyytää koodia.

Laajennus ei koskaan lähetä lomaketta, joten tarkista sivu ja kirjaudu itse. Sovellus kertoo aina, kun se antaa kirjautumistiedon selaimelle.

Jos laajennus ei löydä kenttiä, kopioi tiedot sovelluksesta.

## Tallenna uusi kirjautumistieto {#save-a-new-login}

Kirjoita käyttäjänimi ja salasana sivulle, mutta älä vielä kirjaudu. Napsauta laajennusta ja valitse **Tallenna kirjautumistieto tälle sivustolle** ja sitten **Jatka sovelluksessa**. Valitse sovelluksessa kansio ja sitten **Ok**.

Jos sinulla on jo kirjautumistieto samalle sivustolle ja käyttäjänimelle, sovellus avaa sen uuden salasanan kanssa.

## Poista selain {#remove-a-browser}

Valitse **Työkalut > Selaimet** ja napsauta selaimen vieressä olevaa painiketta. Tee näin, jos et enää käytä selainta tai jos joku muu on päässyt siihen.

## Mitä ei täytetä {#what-is-not-filled-in}

Maksukortteja, osoitteita, API-avaimia, SSH-avaimia ja itse lisäämiäsi kenttiä ei koskaan anneta selaimelle. Kopioi ne sovelluksesta.

## Onko se turvallista? {#is-it-safe}

Laajennus näyttää kirjautumistiedot vain omassa ikkunassaan, jota verkkosivu ei voi muuttaa eikä peittää. Sovellus tarkistaa osoitteen ennen kuin se antaa mitään, joten samannäköisessä osoitteessa oleva sivu ei saa mitään. Selain ei säilytä salasanojasi.

Laajennus ei voi suojata tietokoneellasi olevalta haittaohjelmalta, joka voisi esiintyä hyväksymänäsi selaimena. Katso [Miltä se ei voi suojata](../security.md#what-it-cant-protect-from).
