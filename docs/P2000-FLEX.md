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

## Speaker-mute en logfilter

P2000 zet een afgeleid mute-bit op slot C. Dat mute-bit verandert de gebruikersinstelling niet: bij uitschakelen van P2000 komt de eerdere luidsprekerstatus terug. De radiotask houdt het decoderpad voor de vastgehouden FLEX-slot open; de DSP capturet FLEX continu en gebruikt geen squelch-open-signaal om FLEX te pauzeren. De nieuwe audio-uitgangstest controleert dat een gemute slot geen speaker-audio geeft maar de decoderroute wel.

Bij het openen van Event Log kiest de app automatisch P2000, Pager (POCSAG) of APRS als die decoder op dat moment actief is. Daarna blijven de bestaande linker-/rechterfilters geheel handmatig. ACARS houdt op dit moment zijn eigen vluchtberichtenlijst in RAM en heeft nog geen Event Log-bron; daarvoor kan de algemene Event Log geen ACARS-filter tonen. De opgeslagen Event Log-records en historische bron-ID's worden niet aangepast.

## Console-diagnose

`flex debug on` reset en activeert counters. `flex stats` toont de vaste inputrate (24 kHz / 1600 baud), frames/synchronisaties, BCH 1-/2-bitcorrecties, confidence-Chase-herstel, onherstelbare codewoorden, adres/vector/page-aantallen, pariteitsbitcorrecties en de grootste phase-correctie in sampleperioden. `flex words` toont de laatste ruwe en gereconstrueerde geldige codewoorden plus de laatste onherstelbare ruwe codeword in hex.

Deze counters worden alleen bij ingeschakelde diagnose bijgewerkt; geen per-codeword tekst wordt naar de console geschreven vanuit de samplecallback. De huidige interface biedt nog geen per-page RSSI of FLEX-specifieke DMA-overrunmeting. De generieke ADC-late counter en een on-air ruwe capture zijn nodig om CPU-/DMA-verlies of het RF-signaal als oorzaak vast te stellen. De huidige consolewaarden op zichzelf bewijzen dat niet.

De decoder ontvangt 1600 baud 2-FSK. Synchronisatie levert ook cycle- en framenummer uit de FIW; de actuele systeemklok is niet nodig om codewoorden of berichten te decoderen. In deze DSP-interface is geen per-event RSSI- of DMA-overrunmeting beschikbaar; de Console rapporteert die daarom niet als gemeten waarde.


### Nieuwe testbuilddiagnose

flex detail vult flex stats aan met ongeldige/missende BIW's, BCH-beschadigde adres/vector-paren, niet-ondersteunde en afgewezen berichtvectoren (lengte/positie), aantal alpha/numerieke vectors, beschadigde codewoorden in die tekstblokken en gemiste pagina's bij een volle UI-wachtrij. De decoder probeert per frame 88 codewoorden; vergelijk frames × 88 met het aantal geldige plus onherstelbare codewoorden uit flex stats.

Een ? in een tekstpagina is een invulwaarde voor tekens uit een onherstelbaar codewoord. Een [ of ] is onderdeel van de FLEX-numerieke tekenset; herhaling wijst vaak op verkeerd gekozen vectorsoort, een beschadigde vector of inhoudelijke codewoordfouten. De interleaver gebruikt een vaste 8-way bitmapping. Als geldige BCH-codewoorden maar onzinnige vectoren/tekens verschijnen, rapporteer dan ook flex words en flex detail.

De pagina-wachtrij teller meet alleen verlies nadat de decoder al een Page heeft gemaakt. Hij kan ontbrekende volledige gebeurtenissen verklaren bij drukte, maar geen beschadigde tekst binnen een pagina. De huidige firmware telt geen FLEX-specifieke ADC/DMA overrun en heeft geen per-frame RSSI of ruwe discriminatoropname; synchronisatieverlies tijdens de datablokken kan daarom niet sluitend aan RF versus sampleverlies worden toegewezen. Een opname van ruwe discriminator-samples is nodig om die stap te onderscheiden.

## P2000 direct kiezen

P2000 heeft ook een eigen instellingenroute: Menu 0 → 4 → 5. Daar staan Decode (Off/On), de frequentie (standaard 169.650 MHz), de optionele enkele capcodefilter (0 4 5 3), de ontvangen pagina's en de eigen capcode-lijst (0 4 5 5). Decode On zet slot C op P2000 FLEX; Off geeft slot C weer vrij. De algemene Pager-keuze onder Menu 0 → 4 → 2 blijft beschikbaar voor POCSAG of P2000.

## Capcodes: eigen lijst (0 4 5 5)

Naast de enkele capcodefilter (0 4 5 3) kan de gebruiker onder **Menu 0 → 4 → 5 → 5 "Capcodes"** tot **11 eigen capcodes** invoeren, bijvoorbeeld de groepscapcodes van brandweer en ambulance in de eigen regio om die tegelijk te monitoren. Er is bewust geen ingebouwde regio-lijst: capcodes voert de gebruiker zelf in.

- Lijst leeg én geen enkele filter: alle capcodes worden getoond (menu toont "All").
- Lijst gevuld: alleen pagina's van die capcodes (plus eventueel de enkele filter van 0 4 5 3) komen in eventlog, badge en toast; een tone-only pagina van een capcode in de lijst wordt ook getoond.
- Invoeren: de draaiknop (of ◀▶/▲▼) kiest de plek, OK opent de invoer, cijfers typen (capcode 1–2097151), OK bewaart; `*` wist de gekozen plek weer leeg; dubbele capcodes worden geweigerd. De lijst blijft bewaard over een power cycle (append-only in het settings-record; oudere records laden een lege lijst en behouden hun P2000-modus).
