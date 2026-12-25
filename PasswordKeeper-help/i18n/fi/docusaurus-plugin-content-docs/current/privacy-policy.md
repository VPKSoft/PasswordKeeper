---
sidebar_position: 7
---

# Selainlaajennuksen tietosuojakäytäntö

*Laajennus ei ole vielä selainten kaupoissa.*

PasswordKeeperin selainlaajennus täyttää kirjautumistiedot, jotka olet tallentanut PasswordKeeper-sovellukseen. Tällä sivulla kerrotaan, mitä se tekee tiedoillasi.

**Mitään ei lähetetä PasswordKeeperin tekijöille eikä kenellekään muulle.** Laajennuksessa ei ole analytiikkaa eikä mainoksia, eikä se ota yhteyttä internetiin. Se on yhteydessä vain samalla tietokoneella olevaan PasswordKeeper-sovellukseen.

| Tieto | Milloin sitä käytetään | Mihin se menee |
| --- | --- | --- |
| Avoinna olevan sivuston osoite ilman sivua | Kun avaat laajennuksen | Sovellukseen, joka etsii sivuston kirjautumistiedot |
| Sivuston kirjautumistietojen nimet ja käyttäjänimet | Kun avaat laajennuksen | Näytetään laajennuksessa |
| Käyttäjänimi ja salasana tai kertakäyttökoodi | Kun valitset kirjautumistiedon | Sovelluksesta avoinna olevalle sivulle |
| Kirjoittamasi käyttäjänimi ja salasana | Kun päätät tallentaa ne | Sivulta sovellukseen |
| Mitä sivu pyytää, kun se luo avainkoodin tai käyttää sitä: käyttäjänimesi ja tunnisteesi sivustolla sekä satunnainen arvo | Kun käytät sivun avainkoodipainiketta laajennuksen avaamisen jälkeen | Sivulta sovellukseen |
| Uuden avainkoodin julkinen avain tai avainkoodilla allekirjoitettu vastaus | Kun tallennat avainkoodin sovelluksessa tai valitset sen kirjautumista varten | Sovelluksesta avoinna olevalle sivulle. Yksityinen avain pysyy sovelluksessa |
| Avain, josta sovellus tunnistaa selaimen | Luodaan, kun yhdistät selaimen | Säilytetään selaimessa. Se ei avaa mitään ilman sovellusta |

Laajennus tallentaa vain avaimen. Muut tiedot unohdetaan, kun laajennus sulkeutuu, eli kun napsautat muualle. Avain poistetaan, kun poistat laajennuksen.

Laajennus voi lukea sivua vasta, kun olet avannut laajennuksen sillä sivulla. Chromessa ja Edgessä tämä kestää niin kauan kuin pysyt samalla sivustolla, ja laajennus käyttää sitä vain siihen, että seuraavien sivujen avainkoodipainikkeet toimivat.

*Avainkoodit tulevat versiossa 1.2.0, jota ei ole vielä julkaistu.*

Sovellus tallentaa kirjautumistietosi salattuina valitsemallesi palvelimelle. Katso [Miten salasanasi on suojattu](security.md).

Kysymyksiä voi esittää [GitHubissa](https://github.com/VPKSoft/PasswordKeeper/issues).
