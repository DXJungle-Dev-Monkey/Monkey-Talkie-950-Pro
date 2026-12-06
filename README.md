<p align="center">
  <img src="assets/startup/monkey-talkie-950-pro.png" alt="Monkey Talkie 950 Pro startup artwork" width="240">
</p>

# Monkey Talkie 950 Pro

**DX Jungle-firmware voor de Radtel RT-950 Pro en Bajeton BJ-9000.**  
Een eigen, niet-officiële DX Jungle-variant, gebaseerd op de firmware van [FerriteFW](https://github.com/FerriteFW/ferrite).

> **Status:** de boottekst toont nu DX Jungle / Monkey Talkie 950 Pro. De volledige illustratie staat als bronbestand in [assets/startup/monkey-talkie-950-pro.png](assets/startup/monkey-talkie-950-pro.png), maar wordt nog niet als afbeelding op het radioscherm getoond. De P2000 FLEX-decoder is nog niet geïmplementeerd. De workflow kan een experimentele, niet-ondertekende Ferrite-basisbuild maken.

## Wat we willen toevoegen

- Het DX Jungle-startupbeeld en de Monkey Talkie-identiteit in de radio.
- Een **ontvangst-only P2000 FLEX-decoder** voor het Nederlandse netwerk, met capcodefiltering.
- Verdere DX Jungle-functies aan deze radio wil toevoegen.

## Belangrijk over P2000

Ferrite bevat al een pagerdecoder voor **POCSAG**, bijvoorbeeld voor DAPNET. P2000 gebruikt **FLEX** op 169,650 MHz. POCSAG-decodering ontvangt dus geen P2000; hiervoor is een aparte FLEX-decoder nodig. Die functie is nog niet aanwezig in deze fork. De technische aanpak staat in [docs/P2000-FLEX.md](docs/P2000-FLEX.md).

## Huidige basis

De fork is gebaseerd op Ferrite voor de Radtel RT-950 Pro en gelijkwaardige hardware, waaronder de Bajeton BJ-9000. De upstream firmware biedt onder meer drie ontvangstslots, APRS, POCSAG-pager, scannen en een bandscope. Zie de [Ferrite-handleiding](https://ferritefw.dev/manual/) voor de huidige basisfuncties.

De buildinstructies staan in [DEVELOPING.md](DEVELOPING.md). Een eigen firmwarebuild is niet hetzelfde als een officiële Ferrite-release; maak eerst een volledige back-up van de radio en volg de herstelstappen uit de handleiding.

## Installeren

Je kunt een experimentele `.ffw` laten bouwen via **Actions → Monkey Talkie firmware → Run workflow**. Download daarna het artifact `monkey-talkie-950-pro-unsigned` bij de afgeronde run en installeer de `.ffw` met Ferrite Console. Het is een niet-ondertekende Ferrite-basisbuild met de nieuwe boottekst; P2000 zit er nog niet in. Maak vóór flashen een volledige back-up en zet in Console **Allow unsigned files** aan. Rechtstreeks flashen vanuit de GitHub-pagina is nog niet beschikbaar.

## Herkomst, licentie en naam

Dit project is een niet-officiële fork van [FerriteFW/ferrite](https://github.com/FerriteFW/ferrite). De oorspronkelijke copyrightvermeldingen en [PolyForm Noncommercial 1.0.0-licentie](LICENSE.md) blijven van toepassing. Niet-commercieel hobbygebruik is toegestaan; verkopen of commercieel aanbieden vereist een aparte commerciële licentie van de rechthebbende.

De namen en logo's van Ferrite zijn niet gebruikt als merkidentiteit voor deze aangepaste firmware. Monkey Talkie is een eigen DX Jungle-projectnaam.
