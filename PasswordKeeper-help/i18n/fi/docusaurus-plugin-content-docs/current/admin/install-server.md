---
sidebar_position: 1
---

# Palvelimen asennus

Kaikki saman ryhmän käyttäjät, kuten perhe tai yritys, käyttävät samaa palvelinta. Pääkäyttäjä huolehtii palvelimesta ja käyttäjistä, mutta ei koskaan näe salasanoja.

Tarvitset tietokoneen, joka on aina päällä, esimerkiksi pienen kotipalvelimen tai vuokratun palvelimen, ja noin puoli tuntia aikaa. Helpoin tapa on [Docker](https://www.docker.com), joka asentaa myös tietokannan. Jos haluat asentaa ilman sitä, katso [palvelimen ohjeet](https://github.com/VPKSoft/PasswordKeeper/blob/develop/server/README.md#install-without-docker) (englanniksi).

## 1. Valitse, kuka voi yhdistää {#1-choose-who-can-connect}

| Kuka yhdistää | Valitsin Linuxissa ja macOS:ssä | Valitsin Windowsissa | Palvelimen osoite |
| --- | --- | --- | --- |
| Vain sama tietokone, kokeilua varten | | | `https://localhost:8443` |
| Oman verkkosi tietokoneet | `--network` | `-Network` | Tietokoneen nimi tai IP-osoite, esimerkiksi `https://nas:8443` tai `https://192.168.1.20:8443` |
| Tietokoneet internetistä | `--domain passwords.example.com` | `-Domain passwords.example.com` | `https://passwords.example.com` |

- **Omassa verkossasi:** anna tietokoneelle kiinteä IP-osoite tai nimi, joka ei vaihdu. Osoite on jokaisessa kutsussa ja jokaisella laitteella. Jos tietokoneessa on palomuuri, salli portti 8443 (TCP).
- **Internetistä:** tarvitset oman verkkotunnuksen, joka johtaa tietokoneeseen, ja porttien 80 ja 443 on oltava auki internetistä. Palvelin hankkii varmenteensa itse.

Yhteydet ovat aina salattuja.

## 2. Asenna ja käynnistä {#2-install-and-start}

1. Asenna [Docker](https://docs.docker.com/get-started/get-docker/) ja [Git](https://git-scm.com/downloads), ja käynnistä Docker.
2. Hae version koodi ja siirry sen `server`-kansioon:

   ```sh
   git clone --branch app-v1.0.0 https://github.com/VPKSoft/PasswordKeeper.git
   cd PasswordKeeper/server
   ```

3. Käynnistä palvelin valitsemallasi valitsimella. Esimerkiksi omaa verkkoasi varten:

   ```sh
   ./setup.sh --docker --network
   ```

   Windowsissa, PowerShellissä:

   ```powershell
   powershell -ExecutionPolicy Bypass -File setup.ps1 -Docker -Network
   ```

Ensimmäinen kerta kestää useita minuutteja. Sen jälkeen palvelin käynnistyy itsestään myös tietokoneen uudelleenkäynnistyksen jälkeen, jos Docker käynnistyy. Valitsin muistetaan, joten sitä ei tarvitse antaa uudelleen.

Säilytä kansio. Siinä ovat asetukset ja alikansiossa `secrets` tietokannan salasanat.

## 3. Etsi kaksi koodia {#3-find-the-two-codes}

Palvelin kirjoittaa lokiinsa kaksi koodia:

```sh
docker compose logs server
```

| Teksti lokissa | Koodi | Mihin sitä tarvitaan |
| --- | --- | --- |
| `Create the account in the app with the setup code …` | **Käyttöönottokoodi** | Pääkäyttäjän tilin luomiseen, kerran. Se vaihtuu aina, kun palvelin käynnistyy, joten käytä uusinta |
| `The app recognizes this server by the server code …` | **Palvelimen koodi** | Osoittaa sovellukselle, että tämä on sinun palvelimesi eikä sitä jäljittelevä palvelin. Se pysyy samana |

Palvelimen koodi ei ole salainen, mutta käyttäjien on saatava se joltakulta, johon he luottavat. Se on mukana kutsuissa. Palvelin, jolla on osoite internetissä, ei tarvitse sitä.

## 4. Luo pääkäyttäjän tili {#4-create-the-admin-account}

1. [Asenna sovellus](../getting-started/installation.md) omalle tietokoneellesi ja valitse **Kirjaudu sisään**.
2. Valitse **Ota uusi palvelin käyttöön**.
3. Anna palvelimen osoite. **Käytä osoitetta, jota muutkin käyttäjät käyttävät,** älä osoitetta `localhost`, sillä sovellus kirjoittaa saman osoitteen kutsuihin.
4. Anna käyttöönottokoodi, käyttäjätunnus, näyttönimi ja pääsalasana, jossa on vähintään 12 merkkiä. Valitse **Jatka**.
5. Sovellus kysyy **palvelimen koodin**. Anna se ja valitse uudelleen **Jatka**.

   ![Uuden palvelimen käyttöönotto](../img/setup.png)

6. Kirjoita palautusavain ja tiliavain muistiin ja anna palautusavaimen loppu. Katso [Avaimesi](../getting-started/your-account.md#your-keys). Jos pääkäyttäjän pääsalasana ja palautusavain katoavat molemmat, kukaan ei voi enää lisätä käyttäjiä.

Pääkäyttäjän tilillä ei voi säilyttää salasanoja. Jos tarvitset niitäkin, [kutsu itsesi](users.md#invite-a-user) toisella käyttäjätunnuksella.

## 5. Varmuuskopioi avain {#5-take-a-backup-of-the-key}

Sovellus tunnistaa palvelimen sen avaimesta. Jos avain katoaa, jokainen käyttäjä tarvitsee uuden palvelimen koodin. Kopioi avain kerran ja pidä se salassa:

```sh
docker compose cp server:/data/key/server.key server.key
```

Ota sitten käyttöön [päivittäiset varmuuskopiot](maintenance.md#backups) ja [lisää käyttäjät](users.md).

## Jos jokin ei toimi {#if-it-doesnt-work}

| Ongelma | Mitä tehdä |
| --- | --- |
| Sovellus ilmoittaa, ettei palvelin vastaa | Tarkista, että `docker compose ps` näyttää palvelimen olevan käynnissä, että osoitteen alussa on `https://` ja lopussa portti ja ettei palomuuri estä yhteyttä. Muut tietokoneet voivat yhdistää vain, jos käytössä on `--network` tai `--domain` |
| `unknown flag: --project-directory` tai Compose-liitännäinen puuttuu | Docker on asennettu ilman Compose-liitännäistä. Jos käytät Ubuntun paketteja, suorita `sudo apt install docker-compose-v2 docker-buildx`. Jos käytät Dockerin paketteja, suorita `sudo apt install docker-compose-plugin docker-buildx-plugin`. Muut ohjeet ovat sivulla [Install Docker Compose](https://docs.docker.com/compose/install/) |
| Yhteys Dockeriin estetään Linuxissa (`permission denied`) | Suorita komennot `sudo`-komennolla |
| Käyttöönottokoodi on väärä | Palvelin on käynnistetty uudelleen. Katso uusin koodi lokista |
| Palvelimen koodi ei ole oikea | Kopioi se uudelleen lokista. Jos se on sama kuin antamasi, osoitteessa vastaa jokin muu |
| Jokin muu | Katso `docker compose logs`. Siinä ei ole salasanoja |
