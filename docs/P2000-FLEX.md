# P2000 FLEX voor Nederland

**Status: ontvangst-only FLEX-decoder aanwezig; praktijkbeelden tonen gedeeltelijke tekst en codewoord-erasureblokken.**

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


## FLEX-foutdiagnose

De decoder markeert onherstelbare alfanumerieke codewoorden als drie vraagtekens; die tekens blijven zichtbaar zodat beschadigde ontvangst niet als correcte tekst wordt voorgesteld. De Console-diagnose is opt-in: voer `flex debug on` uit en daarna `flex stats`. De BCH-tellers tonen achtereenvolgens één-bitcorrecties, twee-bitcorrecties, confidence-Chase-herstel (meer dan twee ruwe bitverschillen) en onherstelbare codewoorden. De teller is cumulatief sinds debug is ingeschakeld.

De BCH-tests gebruiken een vaste bekende FLEX-codewoordfixture en proberen systematisch alle 32 enkelbit- en 496 dubbelbitfouten. Een synthetische test van de audioketen controleert daarnaast een compleet frame en de bestaande berichtparser. Dit bevestigt correctie en parsergedrag onder gecontroleerde invoer; zonder opgenomen discriminator-audio of onafhankelijke ruwe FLEX-capture kan het niet vaststellen waarom een specifieke livecodewoord onherstelbaar was.

De decoder ontvangt 1600 baud 2-FSK. Synchronisatie levert ook cycle- en framenummer uit de FIW; de actuele systeemklok is niet nodig om codewoorden of berichten te decoderen. In deze DSP-interface is geen per-event RSSI- of DMA-overrunmeting beschikbaar; de Console rapporteert die daarom niet als gemeten waarde.