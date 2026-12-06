<p align="center">
  <img src="assets/logo/dxjungle-monkey-talkie.svg" alt="DX Jungle Monkey Talkie 950 Pro" width="720">
</p>

# Monkey Talkie 950 Pro

**DX Jungle-firmware voor de Radtel RT-950 Pro en Bajeton BJ-9000.**  
Een eigen, niet-officiële DX Jungle-variant, gebaseerd op de firmware van [FerriteFW](https://github.com/FerriteFW/ferrite).

> **Status:** de fork is net gestart. De code is op dit moment nog de Ferrite-basis. De DX Jungle-aanpassingen en P2000-ondersteuning zijn nog in ontwikkeling. Installeer deze repository dus nog niet als een kant-en-klare Monkey Talkie-release.

## Wat we willen toevoegen

- De DX Jungle-uitstraling en eigen Monkey Talkie-identiteit.
- Een **ontvangst-only P2000 FLEX-decoder** voor het Nederlandse netwerk, met capcodefiltering.
- Verdere DX Jungle-functies die Leo aan deze radio wil toevoegen.

## Belangrijk over P2000

Ferrite bevat al een pagerdecoder voor **POCSAG**, bijvoorbeeld voor DAPNET. P2000 gebruikt **FLEX** op 169,650 MHz. POCSAG-decodering ontvangt dus geen P2000; hiervoor is een aparte FLEX-decoder nodig. Die functie is nog niet aanwezig in deze fork. De technische aanpak staat in [docs/P2000-FLEX.md](docs/P2000-FLEX.md).

## Huidige basis

De fork is gebaseerd op Ferrite voor de Radtel RT-950 Pro en gelijkwaardige hardware, waaronder de Bajeton BJ-9000. De upstream firmware biedt onder meer drie ontvangstslots, APRS, POCSAG-pager, scannen en een bandscope. Zie de [Ferrite-handleiding](https://ferritefw.dev/manual/) voor de huidige basisfuncties.

De buildinstructies staan in [DEVELOPING.md](DEVELOPING.md). Een eigen firmwarebuild is niet hetzelfde als een officiële Ferrite-release; maak eerst een volledige back-up van de radio en volg de herstelstappen uit de handleiding.

## Herkomst, licentie en naam

Dit project is een niet-officiële fork van [FerriteFW/ferrite](https://github.com/FerriteFW/ferrite). De oorspronkelijke copyrightvermeldingen en [PolyForm Noncommercial 1.0.0-licentie](LICENSE.md) blijven van toepassing. Niet-commercieel hobbygebruik is toegestaan; verkopen of commercieel aanbieden vereist een aparte commerciële licentie van de rechthebbende.

De namen en logo's van Ferrite zijn niet gebruikt als merkidentiteit voor deze aangepaste firmware. Monkey Talkie is een eigen DX Jungle-projectnaam.
