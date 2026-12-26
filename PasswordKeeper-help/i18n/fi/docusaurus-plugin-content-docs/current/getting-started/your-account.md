---
sidebar_position: 2
---

# Oma tili

Luot tilin kerran ja käytät sitä sen jälkeen kaikilla laitteillasi. Sovelluksen käyttö alkaa kirjautumisella. Myöhemmin löydät kaiken tilistäsi kohdasta **Työkalut > Palvelintili**.

![Kirjautuminen](../img/sign_in.png)

## Luo tili {#create-the-account}

1. Pyydä kutsu palvelimen pääkäyttäjältä. Se on yksi rivi tekstiä, joka toimii kerran ja 7 päivän ajan. Liitä se sellaisenaan, ilman rivinvaihtoja.
2. Valitse kirjautumisnäkymässä **Minulla on kutsu** ja liitä kutsu.
3. Valitse pääsalasana, jossa on vähintään 12 merkkiä. Useampi satunnainen sana on hyvä valinta. Älä käytä salasanaa, joka sinulla on jossain muualla. Valitse **Jatka**.

   ![Tilin luominen kutsulla](../img/invitation.png)

4. Sovellus näyttää kaksi avainta. Kirjoita ne paperille tai tulosta ne. Osoita sitten, että palautusavain on sinulla, kirjoittamalla sen viimeiset 8 merkkiä, ja valitse **Luo tili**.

   ![Palautusavain ja tiliavain](../img/keys.png)

Olet nyt kirjautunut sisään. Jatka [lisäämällä salasanoja](../using/entries.md) tai [tuomalla ne toisesta salasanojen hallintaohjelmasta](other-password-managers.md) tai [aiemman version tiedostosta](moving-from-files.md).

Jos sovellus ilmoittaa, että kutsu on väärä, käytetty tai liian vanha, pyydä pääkäyttäjältä uusi.

## Avaimesi {#your-keys}

| | Mihin sitä tarvitaan | Missä sitä säilytetään |
| --- | --- | --- |
| **Pääsalasana** | Tarvitaan aina, kun kirjaudut tai avaat näkymän lukituksen | Muistissasi |
| **Tiliavain** | Tarvitaan pääsalasanan lisäksi, kun kirjaudut uudella laitteella. Sovellus muistaa sen laitteella | Näet sen laitteella, jolla olet kirjautuneena, painikkeella **Näytä tiliavain** |
| **Palautusavain** | Avaa tilin, jos pääsalasana tai tiliavain katoaa | Paperilla turvallisessa paikassa. Sitä ei näytetä uudelleen |

**Jos kadotat sekä pääsalasanan että palautusavaimen, menetät salasanasi.**

## Kirjaudu toisella laitteella {#sign-in-on-another-device}

1. Avaa **Työkalut > Palvelintili** laitteella, jolla olet kirjautuneena. Näet siinä palvelimen osoitteen ja **palvelimen koodin**. Tiliavaimen näet valitsemalla **Näytä tiliavain**.
2. [Asenna sovellus](installation.md) uudelle laitteelle ja valitse **Kirjaudu sisään**.
3. Anna palvelimen osoite, käyttäjätunnuksesi ja pääsalasana.
4. Sovellus kysyy yleensä palvelimen koodin, joka osoittaa palvelimen oikeaksi. Anna se ja valitse uudelleen **Kirjaudu sisään**.

   ![Sovellus kysyy palvelimen koodia](../img/server_code.png)

5. Anna tiliavain, kun sovellus kysyy sitä.

Sovellus muistaa molemmat, joten myöhemmin tarvitset vain pääsalasanan. Jos sinulla ei ole toista laitetta, pyydä palvelimen koodi pääkäyttäjältä ja katso tiliavain paperistasi.

Jos sovellus ilmoittaa myöhemmin, että palvelin ei ole sama kuin ennen, älä jatka, ennen kuin pääkäyttäjä on kertonut, että palvelimella on uusi koodi.

Sovellus kirjautuu ulos, kun suljet sen. Kun näkymä on lukittu, avaimet on pyyhitty muistista, ja tarvitset jatkamiseen pääsalasanan. Versiossa 1.0.0 anna se napsauttamalla lukittua näkymää.

![Näkymän lukituksen avaaminen](../img/unlock.png)

## Jos kadotat salasanan, avaimen tai laitteen {#if-you-lose-a-password-a-key-or-a-device}

- **Pääsalasana tai tiliavain:** valitse kirjautuessasi **Salasanani tai tiliavaimeni on kadonnut**. Tarvitset palautusavaimen. Saat uuden pääsalasanan, tiliavaimen ja palautusavaimen, ja muut laitteesi kirjataan ulos. Kirjoita uudet avaimet muistiin, sillä vanhat eivät enää toimi.
- **Laite:** kirjaa laite ulos luettelosta, joka on näkymän **Työkalut > Palvelintili** lopussa, ja vaihda pääsalasana. Laitteella olevaa kopiota ei voi avata ilman pääsalasanaa.

## Palvelintilin näkymä {#your-account-view}

![Palvelintili](../img/account.png)

**Avaimen sormenjälki** on numero, jolla muut voivat tarkistaa jakavansa juuri sinulle eivätkä jollekulle muulle. Katso [Vertaa sormenjälkiä](../sharing.md#compare-fingerprints).
