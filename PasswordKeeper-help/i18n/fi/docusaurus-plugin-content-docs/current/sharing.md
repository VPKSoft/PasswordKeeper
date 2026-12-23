---
sidebar_position: 4
---

# Jakaminen

Salasanat jaetaan pitämällä ne **jaetussa kansiossa**. Jokainen, joka voi käyttää kansiota, näkee sen sisällön, ja muutokset tulevat kaikille. Omia kansioitasi ei koskaan jaeta.

Kun jaat jotain ensimmäistä kertaa:

1. [Luo jaettu kansio](#create-a-shared-folder).
2. [Valitse, kuka voi käyttää sitä](#share-the-folder).
3. [Lisää salasanat siihen](#put-passwords-in-the-folder).

Toinen käyttäjä tarvitsee tilin samalle palvelimelle. Jos hänellä ei ole tiliä, pyydä pääkäyttäjää [kutsumaan hänet](admin/users.md#invite-a-user).

## Luo jaettu kansio {#create-a-shared-folder}

Tarvitset roolin **Hallinnoija**. Näet roolisi kohdassa **Työkalut > Palvelintili**, ja pääkäyttäjä voi vaihtaa sen. Muiden sinulle jakamien kansioiden käyttöön roolia ei tarvita.

1. Valitse **Merkinnät > Lisää kansio** ja anna nimi.
2. Valitse **Jaettu kansio**. Tätä ei voi muuttaa myöhemmin.
3. Valitse **Ok**. Sovellus kysyy sitten, kuka voi käyttää kansiota.

![Uusi jaettu kansio](./img/new_folder.png)

## Jaa kansio {#share-the-folder}

1. Valitse kansio ja sitten **Merkinnät > Jakaminen**, ellei näkymä ole jo auki.
2. Valitse käyttäjä tai ryhmä.
3. Jos et ole aiemmin jakanut käyttäjälle mitään, [vertaa sormenjälkeä](#compare-fingerprints).

   ![Sormenjäljen vertaaminen](./img/sharing_compare.png)

4. Valitse oikeus ja sitten **Lisää**.

   | Oikeus | Mitä voi tehdä |
   | --- | --- |
   | **Luku** | Nähdä merkinnät ja kopioida salasanat |
   | **Merkintöjen muutos** | Lisäksi lisätä, muuttaa ja poistaa merkintöjä |
   | **Hallinta** | Lisäksi nimetä kansion uudelleen, poistaa sen ja valita, kuka voi käyttää sitä |

5. Valitse **Tallenna**. Mitään ei jaeta ennen sitä.

![Kansion jakaminen](./img/sharing.png)

Kansio ilmestyy toisen käyttäjän sovellukseen noin minuutissa.

Voit muuttaa oikeutta myöhemmin samassa näkymässä. Jos käyttäjällä on pääsy sekä suoraan että ryhmän kautta, laajin oikeus on voimassa.

**Anna jokaisen kansion hallinta vähintään kahdelle käyttäjälle.** Jos ainoa hallintaoikeuden haltija menettää tilinsä, kukaan ei voi muuttaa pääsyä, ei edes pääkäyttäjä.

## Lisää salasanat kansioon {#put-passwords-in-the-folder}

- **Uusi merkintä:** valitse jaettu kansio ja sitten **Merkinnät > Lisää merkintä**.
- **Merkintä, joka sinulla jo on:** valitse se ja sitten **Merkinnät > Muokkaa**. Valitse jaettu kansio kohdassa **Kansio** ja sitten **Ok**. Merkintä siirtyy sinne, joten se ei ole enää omassa kansiossasi.

![Merkinnän siirtäminen jaettuun kansioon](./img/move_to_shared.png)

Jaettujen kansioiden nimen perässä on luettelossa *(jaettu)*, jotta et jaa mitään vahingossa. Jos haluat lopettaa yhden merkinnän jakamisen, siirrä se takaisin omaan kansioosi ja vaihda sen salasana.

Kansiosta ei voi jakaa vain yhtä merkintää. Luo erillinen jaettu kansio niille, joiden pitää nähdä vain osa salasanoista.

## Käytä sinulle jaettua kansiota {#use-a-folder-shared-with-you}

Kansio, jossa on ihmisten kuva, on jaettu. Se ilmestyy itsestään, kun joku jakaa sen sinulle, ja käytät sen merkintöjä kuten omiasi. Jos sinulla on vain lukuoikeus, sovellus ei anna muokata tai poistaa niitä.

![Toisen käyttäjän jakama kansio](./img/shared_with_me.png)

**Merkinnät > Jakaminen** näyttää, ketkä muut voivat käyttää kansiota. Jos kansiossa lukee *(odottaa pääsyä)*, sinulla ei ole vielä sen avainta. Saat avaimen, kun joku kansion hallinnasta vastaava seuraavan kerran käyttää sovellusta.

## Vertaa sormenjälkiä {#compare-fingerprints}

Jokaisen nimen alla oleva numero on käyttäjän avainten sormenjälki. Jos palvelimelle olisi murtauduttu, joku voisi yrittää antaa sinulle omat avaimensa käyttäjän avainten sijaan. Varmista asia soittamalla käyttäjälle ja vertaamalla numeroa siihen, jonka hän näkee kohdassa **Työkalut > Palvelintili**. Yksi kerta riittää, sillä sovellus muistaa avaimet.

Jos käyttäjän avaimet muuttuvat myöhemmin, sovellus ei jaa hänelle mitään. Ota yhteyttä käyttäjään ja pääkäyttäjään.

## Poista joku {#remove-someone}

1. Valitse kansio ja sitten **Merkinnät > Jakaminen**.
2. Valitse **Poista** käyttäjän tai ryhmän vierestä ja sitten **Tallenna**. Kansio saa uuden avaimen, eivätkä poistetut voi avata mitään, mikä tallennetaan sen jälkeen.
3. He voivat yhä muistaa sen, minkä ovat jo nähneet, tai heillä voi olla siitä kopio. Sovellus luettelee nämä salasanat. Vaihda ne palveluissa, joissa niitä käytetään.

![Vaihdettavat salasanat](./img/removed.png)

## Ryhmät {#groups}

Ryhmän avulla jaat kansion usealle käyttäjälle kerralla. Kun joku liittyy ryhmään tai lähtee siitä, hänen pääsynsä kaikkiin ryhmän kansioihin muuttuu. Näet ryhmäsi kohdassa **Työkalut > Ryhmät**.

![Ryhmän jäsenet](./img/group.png)

### Luo ryhmä {#create-a-group}

Tarvitset roolin **Hallinnoija**.

1. Valitse **Työkalut > Ryhmät**, anna nimi ja valitse **Luo ryhmä**.
2. Valitse käyttäjä ja sitten **Lisää**. Toista tämä jokaiselle jäsenelle.
3. Valitse **Ryhmän hallinnoija** vähintään yhdelle muulle käyttäjälle. Ryhmän hallinnoijat valitsevat jäsenet.
4. Valitse **Tallenna**.

Jaa sitten kansioita ryhmälle samalla tavalla kuin käyttäjälle.

![Ryhmälle jaettu kansio](./img/sharing_group.png)

### Hyväksy jäsenet {#approve-members}

Myös pääkäyttäjä voi luoda ryhmiä ja lisätä jäseniä, mutta ryhmän hallinnoijan on hyväksyttävä heidät. Näin pääkäyttäjä ei voi päästää ketään sisään salaa. Sovellus kertoo, kun joku odottaa.

1. Valitse **Näytä ryhmät** tai **Työkalut > Ryhmät**.
2. Valitse **Hyväksy** niiden kohdalla, jotka tunnet. Vertaa sormenjälkiä kuten jakaessasi.
3. Valitse **Ota käyttöön**, jos ryhmä on uusi, tai muuten **Tallenna**.

![Hyväksyntää odottavat jäsenet](./img/group_approve.png)

### Poista jäsen {#remove-a-member}

Valitse **Poista** ja sitten **Tallenna**. Jäsen menettää pääsyn kaikkiin ryhmän käyttämiin kansioihin, ja sovellus luettelee vaihdettavat salasanat.

## Poista jaettu kansio {#delete-a-shared-folder}

Valitse kansio ja sitten **Merkinnät > Poista**. **Kansio ja kaikki sen sisältö poistetaan kaikilta, eikä sitä voi palauttaa.** Jos haluat säilyttää salasanat, siirrä merkinnät ensin toiseen kansioon.
