---
sidebar_position: 2
---

# Käyttäjien lisääminen ja hallinta

Kirjaudu sisään pääkäyttäjänä ja valitse **Työkalut > Palvelintili**. Käyttäjät ovat välilehdellä **Käyttäjät**.

![Käyttäjät](../img/admin_users.png)

## Kutsu käyttäjä {#invite-a-user}

1. Valitse **Kutsu käyttäjä**.
2. Anna käyttäjätunnus ja näyttönimi. Käyttäjätunnuksessa voi olla kirjaimia a–z, numeroita ja merkkejä `.` `_` `@` `-`. Muut näkevät näyttönimen, kun he jakavat jotain.
3. Valitse rooli. Voit vaihtaa sen myöhemmin.

   | Rooli | Mitä voi tehdä |
   | --- | --- |
   | **Jäsen** | Säilyttää salasanoja ja käyttää hänelle jaettuja kansioita |
   | **Hallinnoija** | Lisäksi luoda jaettuja kansioita ja ryhmiä |

   ![Käyttäjän kutsuminen](../img/admin_invite.png)

4. Valitse **Luo kutsu**. Kutsu on yksi rivi tekstiä, jossa ovat palvelimen osoite, salainen koodi ja palvelimen koodi.

   ![Kutsu](../img/admin_invited.png)

5. Kopioi kutsu ja anna se käyttäjälle turvallisesti, esimerkiksi salatussa viestissä tai kasvotusten. Se, joka käyttää kutsun ensimmäisenä, voi luoda tilin. Kutsua ei näytetä uudelleen.
6. Pyydä käyttäjää [asentamaan sovellus](../getting-started/installation.md) ja [luomaan tili](../getting-started/your-account.md#create-the-account). Käyttäjä valitsee pääsalasanan, etkä sinä koskaan näe sitä.

Kun käyttäjä on luonut tilin, sarakkeessa **Tila** lukee *Kutsuttu*-tekstin sijaan *Käytössä*.

Kutsu toimii kerran ja 7 päivän ajan. Jos se vanhenee tai katoaa, valitse **Uusi kutsu**. Aiempi kutsu lakkaa silloin toimimasta.

:::tip

Kutsussa on sama osoite, jota käytit kirjautuessasi. Jos se on `https://localhost:8443`, kutsu toimii vain palvelintietokoneella. Kirjaudu ulos ja kirjaudu sisään osoitteella, johon käyttäjät voivat yhdistää.

:::

## Anna käyttäjälle pääsy salasanoihin {#give-the-user-access-to-passwords}

Et voi tehdä tätä itse, koska pääkäyttäjällä ei ole salasanoja. Jaetun kansion hallinnasta vastaavan on [jaettava se](../sharing.md#share-the-folder) käyttäjälle tai ryhmälle. Voit valmistella asiaa lisäämällä käyttäjän [ryhmään](#groups).

## Muuta käyttäjän tietoja {#change-a-user}

- **Nimi:** napsauta kynää näyttönimen vieressä. Käyttäjätunnusta ei voi muuttaa.
- **Rooli:** valitse luettelosta toinen. Jos hallinnoijasta tulee jäsen, hänen pääsynsä jaettuihin kansioihin säilyy, mutta hän ei voi luoda uusia.

## Kun joku lähtee {#when-someone-leaves}

1. Sammuta kytkin sarakkeessa **Tila**. Palvelin ei enää päästä käyttäjää sisään millään laitteella.
2. Jaettujen kansioiden ja ryhmien avaimet vaihtuvat, kun joku niiden hallinnasta vastaava seuraavan kerran käyttää sovellusta. Pyydä heitä tekemään se pian.
3. Muistuta heitä myös vaihtamaan käyttäjän näkemät salasanat niissä palveluissa, joissa niitä käytetään, sillä sovellus ei voi tässä tapauksessa luetella niitä.

Voit kääntää kytkimen takaisin, jos käyttäjä palaa.

**Poista** poistaa tilin pysyvästi, ja **käyttäjän omat salasanat menetetään**. Jos käyttäjän allekirjoituksia tarvitaan jaetuissa kansioissa tai ryhmissä, hänet voi vain poistaa käytöstä.

## Jos käyttäjä ei pääse kirjautumaan {#if-a-user-cant-sign-in}

| Mitä tapahtui | Mitä tehdä |
| --- | --- |
| Pääsalasana tai tiliavain on kadonnut | Käyttäjä valitsee kirjautuessaan **Salasanani tai tiliavaimeni on kadonnut** ja tarvitsee palautusavaimen |
| Myös palautusavain on kadonnut | Kukaan ei voi avata käyttäjän omia salasanoja. Poista käyttäjä käytöstä tai kokonaan ja kutsu hänet uudelleen uudella käyttäjätunnuksella |
| Laite on kadonnut | Käyttäjä kirjaa sen ulos toisella laitteella kohdassa **Työkalut > Palvelintili** ja vaihtaa pääsalasanan. Jos toista laitetta ei ole, poista käyttäjä käytöstä, kunnes hänellä on uusi laite |
| Sovellus kysyy palvelimen koodia | Katso se kohdasta **Työkalut > Palvelintili** tai palvelimen lokista |

Et voi nollata pääsalasanaa.

## Ryhmät {#groups}

Ryhmän avulla kansion voi jakaa usealle käyttäjälle kerralla. Hallinnoijat voivat [luoda ryhmiä](../sharing.md#groups) itse, mutta voit myös tehdä sen heidän puolestaan välilehdellä **Ryhmät**.

![Ryhmät](../img/admin_groups.png)

1. Anna ryhmän nimi ja valitse **Luo ryhmä**.
2. Avaa ryhmä sen nimen edessä olevalla painikkeella.
3. Valitse käyttäjä, valitse **Ryhmän hallinnoija** ja sitten **Lisää**. Ensimmäisen on oltava ryhmän hallinnoija. Kaksi on parempi kuin yksi.
4. Lisää muut jäsenet.
5. Pyydä ryhmän hallinnoijaa avaamaan **Työkalut > Ryhmät**, hyväksymään jäsenet ja ottamaan ryhmä käyttöön. Ryhmää ei voi käyttää ennen sitä, koska et voi yksin päästää ketään salasanoihin.

**Poista** lopettaa jäsenen pääsyn palvelimella heti. Ryhmää, jota jaettu kansio käyttää, ei voi poistaa.

## Tapahtumaloki {#audit-log}

Välilehti **Tapahtumaloki** näyttää, kuka on tehnyt mitäkin: kirjautumiset, käyttäjien ja ryhmien muutokset sekä muutokset siihen, kuka voi käyttää jaettuja kansioita. Kansioiden nimiä siinä ei ole, sillä palvelin ei tiedä niitä.

![Tapahtumaloki](../img/admin_audit.png)

## Anna pääkäyttäjän rooli jollekulle muulle {#give-the-admin-role-to-someone-else}

Pääkäyttäjiä on vain yksi.

1. Valitse **Siirrä pääkäyttäjän rooli**.
2. Anna seuraavalle pääkäyttäjälle uusi käyttäjätunnus ja kirjoita oma pääsalasanasi.
3. Anna kutsu seuraavalle pääkäyttäjälle turvallisesti. Kun hän hyväksyy sen, **oma pääkäyttäjän tilisi poistetaan**.

![Pääkäyttäjän roolin siirtäminen](../img/admin_transfer.png)
