---
sidebar_position: 3
---

# Varmuuskopiot ja päivitykset

Suorita komennot palvelintietokoneen `server`-kansiossa.

## Varmuuskopiot {#backups}

**Ilman varmuuskopioita kaikki salasanat voidaan menettää, jos tietokone hajoaa.** Varmuuskopioi tietokanta joka päivä ja säilytä kopioita toisella tietokoneella. Varmuuskopiolla ei voi avata salasanoja, mutta pidä se omana tietonasi, sillä siitä näkyvät käyttäjien nimet ja se, kuka jakaa kenenkin kanssa.

```sh
docker compose exec -T db pg_dump -U postgres --format=custom --file=/tmp/password-keeper.dump password_keeper
docker compose cp db:/tmp/password-keeper.dump password-keeper.dump
docker compose exec -T db rm /tmp/password-keeper.dump
```

Englanninkielisessä ohjeessa [Back up and restore the server](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/BACKUP.md) on komentosarja päivittäiseen varmuuskopiointiin, ja siinä kerrotaan, miten varmuuskopio tarkistetaan ja palautetaan. Lue siitä myös, mitä käyttäjien pitää tehdä palauttamisen jälkeen.

Palvelimen avain tarvitsee [oman varmuuskopionsa](install-server.md#5-take-a-backup-of-the-key), kerran.

## Palvelimen päivitys {#update-the-server}

Sovelluksella ja palvelimella on sama versio, ja ne toimivat yhdessä, kun version ensimmäinen numero on sama. Päivitä ensin palvelin ja sitten sovellukset.

1. Ota varmuuskopio.
2. Lue uuden version [julkaisutiedot](https://github.com/VPKSoft/PasswordKeeper/releases).
3. Hae uusi versio ja käynnistä se. Kirjoita kohtaan `X.Y.Z` version numero:

   ```sh
   git fetch --tags
   git checkout app-vX.Y.Z
   ./setup.sh --docker
   ```

   Windowsissa viimeinen komento on `powershell -ExecutionPolicy Bypass -File setup.ps1 -Docker`.

Salasanat, käyttäjät ja yhteyksien valitsin säilyvät.

## Tarkista, että palvelin toimii {#check-that-the-server-works}

Avaa palvelimen osoite, jonka loppuun on lisätty `/health/ready`, esimerkiksi `https://nas:8443/health/ready`. Sivulla lukee `Healthy`, kun palvelin ja tietokanta toimivat. Selain varoittaa varmenteesta, jos palvelimella ei ole osoitetta internetissä. Sovellus ei tarvitse selaimen luottamusta, koska se käyttää palvelimen koodia.

## Pysäytä ja käynnistä {#stop-and-start}

```sh
docker compose stop
docker compose start
```

Käyttäjät voivat lukea salasanojaan palvelimen ollessa pysäytettynä, mutta eivät muuttaa niitä. Katso [Ilman yhteyttä](../using/devices.md#without-a-connection).

Älä käytä komentoa `docker compose down --volumes`. Se poistaa tietokannan ja palvelimen avaimen.

## Muuta, kuka voi yhdistää {#change-who-can-connect}

Suorita asennuskomento uudelleen toisella valitsimella, joka on kohdassa [Valitse, kuka voi yhdistää](install-server.md#1-choose-who-can-connect). Jos haluat taas sallia vain saman tietokoneen, poista ensin tiedosto `.env`.

Jos osoite vaihtuu, jokaisen käyttäjän on annettava uusi osoite kirjautuessaan. Sovellus kysyy silloin myös palvelimen koodin ja tiliavaimen, koska se tuntee palvelimen osoitteen perusteella.

## Siirrä palvelin toiselle tietokoneelle {#move-the-server-to-another-computer}

1. Pysäytä palvelin komennolla `docker compose stop server` ja ota sitten tietokannasta uusi varmuuskopio. Tietokannan on oltava yhä käynnissä.
2. Asenna palvelin uudelle tietokoneelle.
3. Palauta tietokanta ja avain englanninkielisen ohjeen kohdan [Restore](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/BACKUP.md#restore) mukaan.

Jos osoite pysyy samana, käyttäjät eivät huomaa mitään.
