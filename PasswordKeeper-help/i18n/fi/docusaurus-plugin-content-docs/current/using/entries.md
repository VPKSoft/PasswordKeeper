---
sidebar_position: 2
---

# Salasanat ja kansiot

Jokainen salasana on merkinnässä, ja jokainen merkintä on kansiossa. Muutokset tallennetaan palvelimelle heti, joten erillistä **Tallenna**-toimintoa ei ole.

## Lisää kansio {#add-a-folder}

Valitse **Merkinnät > Lisää kansio** ja anna nimi. Jos valitset **Jaettu kansio**, voit [jakaa](../sharing.md) sen sisällön. Siihen tarvitaan hallinnoijan rooli.

## Lisää merkintä {#add-an-entry}

1. Valitse kansio ja sitten **Merkinnät > Lisää merkintä**.
2. Valitse tyyppi.
3. Täytä tarvitsemasi tiedot. Vain nimi kannattaa antaa aina, sillä se näkyy luettelossa.
4. Valitse **Ok**.

![Uusi merkintä](../img/add.png)

- Salasanan vieressä oleva nuolipainike muodostaa uuden salasanan.
- Tunnisteiden avulla löydät yhteen kuuluvat merkinnät. Ne eivät vaikuta kansioon.
- Jos haluat lisätä kertakäyttökoodin, katso [Kertakäyttökoodit](one-time-codes.md).
- Valitse **Käytä Markdown:ia**, jos haluat muotoilla muistiinpanot [Markdownilla](https://www.markdownguide.org/basic-syntax/).

## Tyypit {#types}

Tyyppi määrää, mitä kenttiä merkinnässä on. Jokaisessa tyypissä on lisäksi nimi, tunnisteet ja muistiinpanot.

| Tyyppi | Mihin |
| --- | --- |
| **Kirjautumistieto** | Käyttäjänimi, salasana ja [kertakäyttökoodit](one-time-codes.md) |
| **Maksukortti** | Luotto- ja pankkikortit |
| **API-avain** | Avain sekä salaisuus, jos palvelu antaa sellaisen |
| **SSH-avain** | Yksityinen avain ja sen salasana sekä julkinen avain |
| **Osoite** | Postiosoite, puhelinnumero ja sähköpostiosoite |

Voit vaihtaa tyypin myöhemmin. Täyttämäsi tiedot säilyvät merkinnässä, vaikka uudessa tyypissä ei olisi samoja kenttiä.

## Omat kentät {#your-own-fields}

Voit lisätä kenttiä mihin tahansa merkintään. Valitse merkintää muokatessasi **Lisää kenttä** ja anna kentälle nimi ja arvo. Arvon vieressä olevat painikkeet ovat vasemmalta oikealle:

- **Salainen** piilottaa arvon kuten salasanan.
- **Monirivinen** antaa tilaa pidemmälle tekstille.
- **Poista kenttä** poistaa kentän ja sen arvon.

![Merkintä, johon on lisätty kaksi kenttää](../img/custom_fields.png)

## Piilota tyhjät kentät {#hide-the-empty-fields}

Poista valitun merkinnän yläpuolelta valinta **Näytä tyhjät kentät**, niin näet vain täytetyt kentät. Sovellus muistaa valinnan tällä laitteella. Merkintää muokatessa kaikki sen kentät ovat näkyvissä.

![Kortti ilman tyhjiä kenttiä](../img/card_short.png)

## Käytä salasanaa {#use-a-password}

Valitse merkintä ja napsauta salasanan vieressä olevaa kopiointipainiketta. Kopioitu tieto tyhjennetään leikepöydältä 15 sekunnin kuluttua. Silmäpainike näyttää salasanan hetken ajan.

## Muokkaa tai siirrä merkintää {#edit-or-move-an-entry}

Valitse merkintä ja sitten **Merkinnät > Muokkaa**. Voit siirtää merkinnän valitsemalla sille toisen kansion. Merkintä saa siinä kansiossa uuden historian.

## Poista {#delete}

Valitse merkintä tai kansio ja sitten **Merkinnät > Poista**.

**Kansion poistaminen poistaa myös kaiken sen sisällön, eikä sitä voi perua.** Sovellus kertoo, montako merkintää kansiossa on.

![Kansion poistaminen](../img/delete_folder.png)

## Palauta vanha versio tai poistettu merkintä {#restore-an-old-version-or-a-deleted-entry}

**Merkinnät > Aiemmat versiot** näyttää, millainen valittu merkintä oli aiemmin. Palvelin säilyttää yleensä 20 viimeisintä versiota. Valitse versio ja sitten **Palauta**.

![Merkinnän aiemmat versiot](../img/history.png)

**Merkinnät > Poistetut merkinnät** näyttää merkinnät, jotka voi vielä palauttaa, yleensä 30 päivän ajan.

![Poistetut merkinnät](../img/deleted.png)
