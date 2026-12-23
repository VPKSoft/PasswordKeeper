---
sidebar_position: 3
---

# Salasanojen siirto tiedostosta

Versio 0.9.2 ja sitä vanhemmat säilyttivät salasanat `.pkd`-tiedostossa. Nyt salasanat ovat palvelimella, ja tiedostoa käytetään vain niiden siirtämiseen ja [varmuuskopioihin](../using/devices.md#save-a-backup-to-a-file).

1. [Luo tili](your-account.md) ja kirjaudu sisään.
2. Valitse **Tiedosto > Tuo tiedosto**, valitse tiedosto ja anna sen salasana.
3. Sovellus vertaa tulosta tiedostoon ja kertoo, jos jotain puuttuu.

![Tiedoston tuonnin tulos](../img/import.png)

Tiedoston luokista tulee omia kansioitasi. Tiedostoa ei muuteta. Voit tuoda saman tiedoston uudelleen, ja jo palvelimella olevat merkinnät ohitetaan.

Kun olet tarkistanut, että kaikki on palvelimella, voit poistaa tiedoston tai säilyttää sen varmuuskopiona.

## Mikä on muuttunut {#what-is-different}

| Versio 0.9.2 | Nyt |
| --- | --- |
| Avaat tiedoston sen salasanalla | Kirjaudut käyttäjätunnuksella ja pääsalasanalla |
| **Tallenna** ja **Tallenna nimellä** | Jokainen muutos tallennetaan heti |
| Luokat | Kansiot, joita voi myös jakaa |
| Kopioit tiedoston muille laitteille | Kirjaudut jokaisella laitteella |
| Poistettu kohde häviää, kun tallennat | [Poistetut merkinnät](../using/entries.md#restore-an-old-version-or-a-deleted-entry) voi palauttaa jonkin aikaa |

Jos et halua käyttää palvelinta, voit pysyä [versiossa 0.9.2](https://github.com/VPKSoft/PasswordKeeper/releases/tag/app-v0.9.2). Älä silloin hyväksy päivitystä, sillä uusi versio ei voi näyttää tiedoston salasanoja ilman kirjautumista. Version 0.9.2 ohje on [GitHubissa](https://github.com/VPKSoft/PasswordKeeper/tree/app-v0.9.2/PasswordKeeper-help/docs) englanniksi.
