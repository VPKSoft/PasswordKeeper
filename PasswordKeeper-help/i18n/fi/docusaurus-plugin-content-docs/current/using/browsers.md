---
sidebar_position: 4
---

# Kirjautumistietojen täyttäminen selaimessa

:::note

Laajennus tarvitsee sovelluksen version 1.1.0 tai uudemman: aiemmissa ei ole **Työkalut**-valikossa kohtaa **Selaimet**. Kukaan ei ole kokeillut sitä macOS:llä eikä Linuxissa Snap- tai Flatpak-pakettina asennetussa selaimessa.

:::

Laajennus täyttää käyttäjänimen, salasanan ja kertakäyttökoodin verkkosivuille. Se saa ne samalla tietokoneella olevasta PasswordKeeper-sovelluksesta, joten sovelluksen on oltava auki ja lukitsematta. Laajennus toimii Chromessa, Edgessä ja muissa Chromiumiin perustuvissa selaimissa sekä Firefoxin versiossa 140 ja uudemmissa.

## Yhdistä selain {#connect-a-browser}

1. Asenna laajennus:
   - **Chrome, Edge ja muut Chromiumiin perustuvat selaimet:** [Chrome Web Storesta](https://chromewebstore.google.com/detail/passwordkeeper/ogofnobcgamijlnolghaljnoafoaejlc). Jos selain kysyy, salli laajennukset muista kaupoista.
   - **Firefox:** [Firefoxin lisäosakaupasta](https://addons.mozilla.org/firefox/addon/passwordkeeper/).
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

## Käytä avainkoodeja {#use-passkeys}

:::note

Avainkoodit tarvitsevat sekä sovelluksesta että laajennuksesta version 1.2.0 tai uudemman.

:::

Avainkoodilla (passkey) kirjaudut ilman salasanaa. PasswordKeeper säilyttää sen kirjautumistiedossa, joten voit käyttää sitä kaikilla tietokoneillasi.

**Näin luot avainkoodin:**

1. Avaa sivuston sivu, jolla voit lisätä avainkoodin, ja napsauta laajennusta tai paina **Alt+Shift+K**.
2. Napsauta sivun painiketta, joka lisää avainkoodin. Laajennuksen ikkuna avautuu.
3. Valitse **Jatka sovelluksessa**, tarkista merkintä sovelluksessa ja valitse **Ok**. Sivu saa avainkoodin vasta, kun se on tallennettu.

Sivusto päättää, kuinka kauan se odottaa, ja aikaa voi olla vain minuutti. Sovellus näyttää jäljellä olevan ajan. Jos aika loppuu, avainkoodia ei tallenneta, ja voit aloittaa sivulla alusta.

**Näin kirjaudut:**

1. Avaa sivu, jolla kirjaudut, ja napsauta laajennusta.
2. Napsauta sivun avainkoodipainiketta ja valitse kirjautumistieto avautuvassa ikkunassa.

Napsauta Firefoxissa laajennusta uudelleen aina, kun sivu vaihtuu. Chromessa ja Edgessä yksi kerta riittää niin kauan kuin pysyt samalla sivustolla. Jos et napsauta laajennusta ensin, selain pyytää avainkoodia omalla tavallaan.

Jos haluat käyttää puhelimessa tai suojausavaimessa olevaa avainkoodia, valitse ikkunassa **Käytä toista avainkoodia tai laitetta**.

- Kaikki, jotka näkevät jaetun kansion, voivat kirjautua siinä olevilla avainkoodeilla.
- Jos merkinnässä on useita saman käyttäjän avainkoodeja, uusin on ensimmäisenä. Ennen kuin poistat vanhemman, tarkista, että voit kirjautua uusimmalla.
- Kun poistat avainkoodin merkinnästä, poista se myös sivuston asetuksista. Jos se on ainoa tapasi kirjautua, lisää ensin toinen.
- Avainkoodien ehdotukset käyttäjänimikentässä sekä toisen sivun sisällä olevan sivun avainkoodit tulevat vain selaimesta.

## Poista selain {#remove-a-browser}

Valitse **Työkalut > Selaimet** ja napsauta selaimen vieressä olevaa painiketta. Tee näin, jos et enää käytä selainta tai jos joku muu on päässyt siihen.

## Mitä ei täytetä {#what-is-not-filled-in}

Maksukortteja, osoitteita, API-avaimia, SSH-avaimia ja itse lisäämiäsi kenttiä ei koskaan anneta selaimelle. Kopioi ne sovelluksesta.

## Onko se turvallista? {#is-it-safe}

Laajennus näyttää kirjautumistiedot vain omassa ikkunassaan, jota verkkosivu ei voi muuttaa eikä peittää. Sovellus tarkistaa osoitteen ennen kuin se antaa mitään, joten samannäköisessä osoitteessa oleva sivu ei saa mitään. Selain ei säilytä salasanojasi.

Avainkoodin yksityinen avain ei koskaan lähde sovelluksesta. Sivu saa vain sillä allekirjoitetun vastauksen, joka kelpaa yhteen kirjautumiseen kyseisellä sivustolla.

Laajennus ei voi suojata tietokoneellasi olevalta haittaohjelmalta, joka voisi esiintyä hyväksymänäsi selaimena. Katso [Miltä se ei voi suojata](../security.md#what-it-cant-protect-from).
