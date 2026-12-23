---
sidebar_position: 3
---

# Kertakäyttökoodit

Monet palvelut pyytävät salasanan lisäksi koodin, joka vaihtuu 30 sekunnin välein. Tätä kutsutaan kaksivaiheiseksi tunnistautumiseksi (2FA), ja koodit ovat kertakäyttösalasanoja (OTP). PasswordKeeper voi luoda ne, joten et tarvitse toista sovellusta.

## Käytä koodia {#use-a-code}

Valitse merkintä. Rengas näyttää, montako sekuntia koodi on vielä voimassa, ja koodin vieressä oleva painike kopioi sen.

![Kertakäyttökoodi](../img/otp.png)

## Lisää koodi merkintään {#add-a-code-to-an-entry}

1. Aloita palvelussa kaksivaiheisen tunnistautumisen käyttöönotto sovelluksella. Palvelu näyttää QR-koodin.
2. Ota QR-koodista kuva, esimerkiksi tietokoneesi kuvakaappaustyökalulla.
3. Muokkaa merkintää PasswordKeeperissä ja napsauta QR-koodipainiketta kohdan **OTP- / 2FA-autentikoinnin URL** vieressä.
4. Valitse kuva, vedä se näkymään tai liitä se leikepöydältä. Valitse **Ok**, kun koodi on luettu.
5. Anna palvelulle koodi, jonka PasswordKeeper nyt näyttää.

![QR-koodin lukeminen](../img/read_qr.png)

Säilytä palvelun antamat varakoodit jossain muualla kuin PasswordKeeperissä. Tarvitset niitä, jos et voi avata salasanojasi.

:::tip

Jos salasana ja kertakäyttökoodi ovat samassa paikassa, tilillesi päässyt saa molemmat. Voit pitää tärkeimpien tiliesi koodit toisella laitteella.

:::

Jos sovellus näyttää koodin sijaan varoitusmerkkejä, QR-koodi ei ollut ajan mukaan vaihtuville koodeille tai se on vioittunut. Lue se palvelusta uudelleen.
