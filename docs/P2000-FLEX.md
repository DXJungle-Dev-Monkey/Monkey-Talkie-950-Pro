# P2000 FLEX voor Nederland

**Status: ontwerpnotitie; er zit nog geen P2000-decoder in deze fork.**

## Doel

Een ontvangst-only P2000-functie voor de Radtel RT-950 Pro en Bajeton BJ-9000. De radio blijft alleen luisteren; deze functie voegt geen zendmogelijkheid toe.

## Protocol

P2000 gebruikt FLEX op 169,650 MHz. De bestaande pagerfunctie in de Ferrite-basis decodeert POCSAG, onder andere voor DAPNET. POCSAG en FLEX zijn verschillende protocollen; de bestaande decoder kan daarom niet simpelweg op de P2000-frequentie worden gezet.

## Gewenste werking

- Een aparte FLEX-decoder die naast POCSAG kan bestaan.
- Capcodes kunnen filteren, met een Limburg-profiel als instelbare startset.
- Berichten tonen in dezelfde pager-/berichtenlijst als de bestaande POCSAG-berichten, met protocol en frequentie duidelijk zichtbaar.
- POCSAG en de bestaande APRS-functies blijven beschikbaar.
- Geen automatische uitzendingen en geen wijziging aan fabriekskalibratie of zendlimieten.

## Technische aanpak

De huidige POCSAG-ontvangst gebruikt de ingebouwde FSK-modem van de BK4829. FLEX vereist een eigen ontvangstpad en decoder. Eerst moet op de radio worden vastgesteld of de FLEX-symbolen betrouwbaar uit de discriminator-audio kunnen worden gehaald en of de decoder binnen de beschikbare CPU-, RAM- en flashruimte past.

De decoder hoort als zelfstandige, no_std digitale-modecomponent te worden ontworpen. De protocolparser moet onafhankelijk blijven van de schermen en de radiohardware, zodat hij op de simulator kan worden gebruikt.

## Werkvolgorde

1. Controleer het radiosignaal en de beschikbare discriminator-audio op 169,650 MHz.
2. Leg modulatie, datasnelheid, synchronisatie en frameverwerking vast met betrouwbare FLEX-documentatie en ontvangen testmateriaal.
3. Bouw een decoder die frames, capcodes en berichttekst oplevert.
4. Koppel de decoder aan de bestaande pagerlijst en voeg capcodefilters toe.
5. Meet CPU-, RAM- en flashgebruik op het doelapparaat voordat de functie in een firmwarebuild wordt opgenomen.

De decoder is pas gereed als echte P2000-ontvangst op de RT-950 Pro/BJ-9000 is gecontroleerd en de bestaande POCSAG-pagerfunctie intact blijft.
