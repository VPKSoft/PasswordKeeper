---
sidebar_position: 1
---

# Sovelluksen asennus

Tarvitset sovelluksen jokaiselle tietokoneelle, jolla käytät salasanojasi. Tarvitset myös tilin palvelimelle. Pyydä kutsu palvelimesi pääkäyttäjältä tai [asenna oma palvelin](../admin/install-server.md).

Lataa sovellus uusimmasta [julkaisusta](https://github.com/VPKSoft/PasswordKeeper/releases/latest). Tiedostot ovat kohdassa **Assets**. `X.Y.Z` on versio.

| Järjestelmä | Tiedosto |
| --- | --- |
| Windows 10 ja 11 | `PasswordKeeper_X.Y.Z_x64-setup.exe` |
| Linux | `PasswordKeeper_X.Y.Z_amd64.AppImage` |
| macOS ja Applen siru (M1 tai uudempi) | `PasswordKeeper_aarch64.app.tar.gz` |

Et tarvitse tiedostoa `latest.json` etkä tiedostoja, joiden pääte on `.sig`. Sovellus käyttää niitä, kun se päivittää itsensä.

## Windows {#windows}

1. Lataa ja suorita `PasswordKeeper_X.Y.Z_x64-setup.exe`.
2. Windows saattaa ilmoittaa suojanneensa tietokoneen, koska se ei tunne sovellusta. Tarkista, että latasit tiedoston yllä olevasta osoitteesta, ja valitse **Lisätietoja** ja sitten **Suorita joka tapauksessa**.
3. Seuraa asennusohjelman ohjeita. Asennus ei vaadi järjestelmänvalvojan oikeuksia.
4. Avaa PasswordKeeper Käynnistä-valikosta.

Jos asennus epäonnistuu, asenna ensin [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section). Windows 11:ssä se on valmiina.

## Linux {#linux}

Sovellus vaatii 64-bittisen Intelin tai AMD:n suorittimen ja järjestelmän, joka on vähintään yhtä uusi kuin Ubuntu 24.04.

1. Lataa `PasswordKeeper_X.Y.Z_amd64.AppImage` ja siirrä se kansioon, jossa se voi pysyä, esimerkiksi `~/Applications`.
2. Salli tiedoston suorittaminen ja käynnistä se:

   ```sh
   chmod +x PasswordKeeper_*_amd64.AppImage
   ./PasswordKeeper_*_amd64.AppImage
   ```

Jos järjestelmä ilmoittaa, että `libfuse.so.2` puuttuu, asenna se. Ubuntu 24.04:ssä komento on `sudo apt install libfuse2t64`.

Jos käynnistät sovelluksen päätteestä Linux Mintissä, se voi ilmoittaa `Failed to load module "xapp-gtk3-module"`. Voit jättää ilmoituksen huomiotta.

Sovellus säilyttää tiliavaimen järjestelmän avainnipussa, kuten GNOME Keyringissä tai KWalletissa. Jos sellaista ei ole, sovellus kysyy tiliavaimen joka kerta, kun kirjaudut.

## macOS {#macos}

:::note

Versio 1.0.0 on käännetty ja sen koodi testattu automaattisesti macOS:llä, mutta kukaan ei ole vielä kokeillut sen käyttöä siinä. [Kerro meille](https://github.com/VPKSoft/PasswordKeeper/issues), jos jokin ei toimi.

:::

1. Lataa `PasswordKeeper_aarch64.app.tar.gz` ja avaa se, niin saat ohjelman `PasswordKeeper.app`.
2. Siirrä `PasswordKeeper.app` **Apit**-kansioon.
3. macOS kieltäytyy avaamasta sovellusta, koska se ei ole App Storesta eikä sitä ole allekirjoitettu Applen varmenteella. Salli se päätteessä:

   ```sh
   xattr -cr /Applications/PasswordKeeper.app
   ```

4. Avaa PasswordKeeper.

## Ensimmäinen käynnistys {#the-first-start}

Sovellus kertoo, että salasanasi ovat palvelimella. Valitse **Kirjaudu sisään** ja jatka sivulta [Oma tili](your-account.md):

- **Sait kutsun:** [luo tili](your-account.md#create-the-account).
- **Sinulla on jo tili:** [kirjaudu toisella laitteella](your-account.md#sign-in-on-another-device).
- **Otat käyttöön uutta palvelinta:** [luo pääkäyttäjän tili](../admin/install-server.md#4-create-the-admin-account).

## Sovelluksen päivitys {#update-the-app}

Valitse **Työkalut > Tietoja**. Jos uusi versio on saatavilla, asenna se napsauttamalla painiketta, jossa on alas osoittava nuoli. Sovellus käynnistyy itsestään uudelleen. Voit myös ladata uuden version ja asentaa sen vanhan päälle. Salasanasi ovat palvelimella, joten päivitys ei koske niihin.

:::warning

Jos käytössäsi on versio 0.9.2 tai vanhempi, lue ennen päivittämistä sivu [Salasanojen siirto tiedostosta](moving-from-files.md). Uusi versio tarvitsee palvelimen.

:::

## Sovelluksen poisto {#remove-the-app}

1. Valitse sovelluksessa **Työkalut > Palvelintili > Poista salasanat tältä laitteelta**. Salasanasi säilyvät palvelimella.
2. Poista PasswordKeeper Windowsissa Windowsin asetuksista. Poista Linuxissa ja macOS:ssä tiedosto tai ohjelma.
