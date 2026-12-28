# Terén

**Body zaměření a povrchy terénu pro Open CAD Studio.**
Naimportujete zaměření a za minutu máte povrch TIN s vrstevnicemi – všechno
ve výkrese, upravitelné a vždy jedním krokem Zpět.

*English: [README.md](README.md)*

> [!TIP]
> ### 🆕 Novinky ve verzi 1.9.0 · 28. 12. 2026
>
> <img src="docs/img/platform-3d-cs.png" width="100%" alt="Plošina vytažená ve svahu v prohlížeči 3D, s výkopem a násypem">
>
> *Plošina vytažená do výšky: výkop oranžově, násyp zeleně, kubatury hned.*
>
> Pro Open CAD Studio 2026.53, stejně jako 1.8.0.
>
> - **Úpravy povrchu přímo v prohlížeči, ve 3D i ve 2D.** V prohlížeči 3D
>   zapněte *Upravit povrch*; přepínač 2D / 3D ukáže terén shora. Ovládání
>   pohledu myší zůstává stejné.
>   - **Body a hrany:** klikněte na bod a táhněte ho nahoru nebo dolů, nebo
>     výšku napište. Klik na hranu ji otočí; nová hrana se ukáže předem.
>   - **Nakreslit hranu:** jedním tahem přejeďte po hřbetu nebo příkopu. Čára
>     se chytá bodů a trojúhelníky se podél ní srovnají.
>   - **Řez:** natáhněte čáru přes terén a body táhněte v řezu dole; kolečko
>     posouvá řez do strany.
>   - **Plošina a jáma:** nakreslete obrys a vytáhněte ho do výšky. Svahy se
>     napojí na terén, výkop a násyp vidíte hned při tažení a výsledek se
>     uloží jako nový povrch.
> - **Kontrola povrchu:** najde vybočující body, hrany napříč hřbetem nebo
>   údolím, ploché trojúhelníky a dlouhé trojúhelníky na okraji a ke každému
>   nálezu nabídne opravu. *Projít jeden po druhém* ukáže každý nález před
>   opravou a po ní.
> - **Zaměření zůstává v bezpečí:** body, které mají v povrchu jinou výšku než
>   v zaměření, jsou fialové a jde je vrátit po jednom i všechny najednou.
>   Zaměřené body ve výkrese se nemění.
> - **Upravit povrch ve výkrese:** jeden nástroj pro výšku bodu i otočení
>   hrany, s náhledem hrany a vrstevnic.
> - **Oprava: Zpět po úpravách trojúhelníků ve výkrese.** Všechny úpravy
>   jedním nástrojem se teď zapíšou najednou a vrátí je jeden Ctrl+Z; dřív
>   mohl povrch zmizet. Dokud nástroj běží, Ctrl+Z vrací poslední klik.
> - Prospektor a prohlížeč se otevřou před oknem Open CAD Studia.
>
> <img src="docs/img/section-3d-cs.png" width="49%" alt="Živý řez přes údolí s body k tažení">
> <img src="docs/img/edit-2d-cs.png" width="49%" alt="Úpravy povrchu ve 2D shora">
>
> *Vlevo živý řez přes údolí, vpravo stejné úpravy ve 2D shora. Klik na obrázek ho otevře v plné velikosti.*

> [!NOTE]
> ### Novinky ve verzi 1.8.0 · 28. 12. 2026
>
> - **Pro Open CAD Studio 2026.53.** Terén 1.7.x se v něm nenačte; Terén
>   1.8.0 zase nepoběží v Open CAD Studiu 2026.52 (tam zůstaňte u 1.7.1).
> - **Jeden povrch, úpravy v Terénu i v Open CAD Studiu:** nativní povrch
>   vytvořený nástrojem *Nativní povrch OCS z povrchu Terénu* zůstane
>   propojený s povrchem Terénu. Když příkazy Open CAD Studia otočíte hranu,
>   přidáte nebo smažete bod nebo povrch zvednete, *Převzít úpravy z OCS*
>   (na pásu karet i v Prospektoru) je přenese do povrchu Terénu. Povrchy
>   s automatickým přepočtem je převezmou samy a úprava vrácená v Open CAD
>   Studiu zmizí i z Terénu.
> - **Prospektor** ukazuje propojený nativní povrch, počet čekajících úprav
>   a to, že se oba povrchy liší.
> - Úpravy v Terénu nativní povrch nezmění: vytvořte ho znovu. Propojené
>   nejsou ani nativní povrchy z verzí 1.7.x, i ty vytvořte znovu.

> [!NOTE]
> ### Novinky ve verzi 1.7.1 · 22. 12. 2026
>
> Opravná verze pro Open CAD Studio 2026.52, bez nových funkcí.
>
> - **Hranice a díry, které kříží spojnice:** povrch se teď ořízne přesně po
>   čáře hranice nebo díry. Dřív mohl okraj u spojnice nesedět a Terén hlásil
>   křížení spojnic, která nebyla. Povrchy, kde spojnice prochází přes hranici
>   nebo díru, přepočítejte.
> - **Export LandXML:** díry se zapisují jako díry (`bndType="void"`), ne jako
>   další vnější hranice.
> - **Úchopy:** při velkém počtu bodů a zapnutých úchopech tras mohly všechny
>   úchopy bez hlášky zmizet. Open CAD Studio dovolí 4096 úchopů; přednost
>   teď mají trasy a profily, zbytek dostanou body. Když na některé body
>   úchop nezbude, Terén to jednou napíše.

> [!NOTE]
> ### Novinky ve verzi 1.7.0 · 21. 12. 2026
>
> - **Pro Open CAD Studio 2026.52.** Terén 1.6.0 se v něm nenačte; Terén
>   1.7.0 zase nepoběží v Open CAD Studiu 2026.51 (tam zůstaňte u 1.6.0).
> - **Nativní povrch OCS přímo z trojúhelníků Terénu:** *Nativní povrch OCS
>   z povrchu Terénu* předá Open CAD Studiu trojúhelníky povrchu Terénu
>   (i se všemi úpravami) napřímo, bez dočasného souboru LandXML, na hladinu
>   C-TOPO a jako jeden krok Zpět. Vlastní příkazy Open CAD Studia pro úpravy
>   povrchu takový povrch nezmění: upravte povrch Terénu a nativní povrch
>   vytvořte znovu.
> - **Nativní trasa OCS:** nový nástroj *Nativní trasa OCS z trasy* vytvoří
>   z trasy Terénu trasu Open CAD Studia (počáteční staničení, oblouky
>   i přechodnice, hladina C-ALIGN) a přidá k ní každou platnou niveletu jako
>   návrhový profil (parabolické, nesouměrné i kruhové zakružovací oblouky,
>   hladina C-ALIGN-PROF) – vše jako jeden krok Zpět. Oblouk s přechodnicí
>   jen na jedné straně Open CAD Studio nepodporuje; nástroj řekne, u kterého
>   vrcholu je.

> [!NOTE]
> ### Novinky ve verzi 1.6.0 · 17. 12. 2026
>
> - **Pro Open CAD Studio 2026.51.** Terén 1.5.x se v něm nenačte; Terén
>   1.6.0 zase nepoběží v Open CAD Studiu 2026.49 (tam zůstaňte u 1.5.2).
> - **Po otevření výkresu už není potřeba příkaz Terénu:** Terén se k výkresu
>   připojí hned, jak se otevře, změní nebo přepne do popředí. Prospektor
>   a kontroly bodů a povrchů sledují výkres v popředí bez spuštění příkazu.
> - **Stavový řádek:** import bodů a tvorba a přepočet povrchu ukazují ve
>   stavovém řádku, na čem Terén pracuje.
> - **Ruční instalace nebo aktualizace** (`nainstalovat.bat`): při dalším
>   spuštění otevře Open CAD Studio Správce pluginů s hláškou „Neshoda
>   otisku“. Klikněte u Terénu na **Znovu schválit** a Open CAD Studio
>   restartujte.

> [!NOTE]
> ### Novinky ve verzi 1.5.2 · 9. 12. 2026
>
> - **Nativní povrch OCS z povrchu Terénu** teď odpovídá povrchu Terénu
>   přesně: Terén předá Open CAD Studiu své trojúhelníky (LANDXMLIMPORT),
>   takže se přenesou úpravy, díry, hranice, max. délka hrany i jméno povrchu
>   a nepřibudou žádné body navíc. Když import selže, použije Terén jako dřív
>   CREATESURFACE z bodů a spojnic.
> - **Zpět:** označení povrchů „jen pro zobrazení“ po otevření výkresu je
>   jeden krok Zpět, ne jeden za každý povrch.

> [!NOTE]
> ### Novinky ve verzi 1.5.1 · 8. 12. 2026
>
> - **Pro Open CAD Studio 2026.49.** Terén 1.5.0 se v něm nenačte; Terén
>   1.5.1 zase nepoběží v Open CAD Studiu 2026.48.
> - **Nativní povrch OCS** zase funguje: Open CAD Studio 2026.49 otevírá
>   u CREATESURFACE okno, Terén proto používá jeho variantu pro příkazový
>   řádek (-CREATESURFACE).
> - **Ruční instalace nebo aktualizace** (`nainstalovat.bat`): při dalším
>   spuštění otevře Open CAD Studio 2026.49 Správce pluginů s hláškou
>   „Neshoda otisku“. Klikněte u Terénu na **Znovu schválit** a Open CAD
>   Studio restartujte – do té doby se karta Terén neobjeví.

> [!NOTE]
> ### Novinky ve verzi 1.5.0 · 3. 12. 2026
>
> - **Pro Open CAD Studio 2026.48.** Starší Terén se v něm nenačte; Terén
>   1.5.0 zase nepoběží v Open CAD Studiu 2026.47.
> - **Nativní povrch OCS.** Nový povrch se nově vytváří jako nativní povrch
>   Open CAD Studia (příkaz CREATESURFACE) – v průvodci *Nový povrch* je to
>   výchozí volba, povrch Terénu zůstává jako záloha. Na kartě povrchu Terénu
>   a na pásu karet je *Nativní povrch OCS z povrchu Terénu* (body, spojnice
>   a první hranice), na pásu i *Nativní povrch OCS z bodů OCS*. Jméno, styl
>   a vrstevnice nativního povrchu řídí OCS; díry, max. délka hrany a úpravy
>   Terénu se nepřenesou (Terén je vypíše).
> - **Prospektor ukazuje nativní objekty OCS** (jen čtení): povrchy pod
>   *Povrchy* (body, trojúhelníky, rozsah výšek, ukázat ve výkrese) a
>   *Nativní body OCS* (číslo, Y, X, Z, popis, skupiny bodů; klik = ukázat).
> - **Podélný profil z nativního povrchu**: v dialogu *Nový podélný profil*
>   jsou i nativní povrchy (předvolí se povrch vybraný ve výkrese); pohled se
>   překreslí i po změně nativního povrchu.
> - **Výška v bodě** pracuje i nad nativním povrchem (vyberte ho ve výkrese
>   a spusťte nástroj).
> - **Oprava:** po zavření a znovuotevření výkresu Prospektor nezamrzne –
>   napíše, ať spustíte libovolný příkaz Terénu, a tím se znovu připojí.
> - **Oprava:** Prospektor se nezavře při importu bodů, jejichž čísla už ve
>   výkrese jsou daleko jinde (opraveno i v 1.4.2).

> [!IMPORTANT]
> ### 🌐 Jak přepnout jazyk (novinka 1.4.1)
> 1. Otevřete **Prospektor** (karta Terén › **Prospektor**).
> 2. V levém panelu v části **Nástroje** klikněte na **Nastavení**.
> 3. V poli **Jazyk / Language** vyberte:
>    - **Automaticky** – podle jazyka Open CAD Studia, jinak podle systému
>    - **Čeština**
>    - **English**
> 4. **Spusťte Open CAD Studio znovu** – teprve pak se změna projeví.
>
> ### ✍️ Jak přidat vlastní jazyk (např. němčinu)
> 1. Stiskněte **Win+R**, napište `%APPDATA%\OpenCADStudio` a Enter.
> 2. Vytvořte tam složku **`teren_preklady`**.
> 3. V ní vytvořte textový soubor pojmenovaný kódem jazyka, např.
>    **`de.txt`** (uložit v UTF-8 – Poznámkový blok to dělá sám).
> 4. Na každý řádek napište **anglický text** přesně tak, jak je v Terénu
>    (přepněte Terén na English, ať ho vidíte), pak ` = ` a překlad:
>    ```
>    # Německý překlad Terénu
>    Prospector = Prospektor
>    Import points = Punkte importieren
>    New surface = Neue Oberfläche
>    ```
>    Když anglický text sám obsahuje ` = ` (např. `Enter = finish`),
>    oddělte obě části **tabulátorem** místo ` = `.
>    Řádky začínající `#` jsou poznámky.
> 5. V **Prospektor › Nastavení › Jazyk / Language** vyberte **`de`**
>    (kód se tam objeví sám).
> 6. **Spusťte Open CAD Studio znovu.** Přeložené texty se ukážou ve vašem
>    jazyce, co nepřeložíte, zůstane anglicky.

![Povrch stávajícího terénu s vrstevnicemi a body zaměření v Open CAD Studiu](manual/img/povrch2.png)

## Proč Terén

- **Funguje hned.** Import pozná formát, oddělovač i kódování a ukáže náhled.
  Nový povrch se sám přepočítá, když se změní body, spojnice nebo hranice.
- **Stav je vždy vidět.** Aktuální ✔ / zastaralý ⚠ povrch, aktivní povrch,
  odkud má bod styl, co akce udělá.
- **Úprava tam, kde se díváte.** Bod přetáhnete ve výkrese, výšku přepíšete
  v tabulce, v panelu *Vlastnosti bodu* v doku nebo z kurzorového menu.
- **Nic se nerozbije omylem.** Každá akce je jeden krok Zpět. Povrch se
  náhodným kliknutím nevybere.
- **České zvyklosti.** S-JTSK, soubory PYXZD od geodeta, Windows-1250.
  Rozhraní česky nebo anglicky.

## Začněte ve čtyřech krocích

1. V Open CAD Studiu otevřete **Správce pluginů**, najděte *Terén* a klikněte
   Instalovat.
2. Záložka **Terén** › **Import bodů** › vyberte soubor › zkontrolujte náhled
   › Importovat.
3. **Nový povrch** › **Stávající terén (z bodů)** – objeví se trojúhelníky,
   vrstevnice a popisy.
4. V **Prospektoru** najdete body, skupiny, povrchy a styly.

Jen se chcete podívat? Otevřete ukázkový výkres `ukazka/teren-sample.dwg` –
malé zaměření v lese s hotovým povrchem.

## Co umí

| Oblast | Co dostanete |
|---|---|
| **Body** | Import z textu a CSV v libovolném pořadí sloupců, ze schránky, z Excelu, LandXML, Trimble JobXML, Leica GSI i z bodů nakreslených ve výkrese; náhled s kontrolou chyb, S-JTSK a duplicit. Ruční body, body na povrchu, kontrola podezřelých výšek, export zpět do textu. |
| **Skupiny bodů** | Pravidla jako věty („mají kód T, PAT“, „číslo 1-50“, „ze souboru …“), vyloučení, ručně přidané body, živý náhled. |
| **Styly bodů** | Značka (křížek, kolečko, strom, šachta, hydrant… nebo vlastní blok), rozložení popisu, desetinná místa; podle kódu, skupiny nebo pro jednotlivý bod. Překrývající se popisy se odsunou. |
| **Povrchy** | TIN (Delaunay) ze skupin bodů a objektů výkresu, spojnice (lomové hrany), hranice a díry, max. délka hrany. |
| **Úpravy trojúhelníků** | Otočit, přidat a smazat hranu, smazat trojúhelník, přidat a odebrat bod – uloží se s povrchem, projeví se hned. |
| **Zobrazení** | Vedlejší a hlavní vrstevnice s popisy, trojúhelníky, obrys, šipky spádu; styly povrchů. |
| **Prohlížeč 3D** | Barvy podle výšky nebo sklonu, převýšení, vrstevnice a spojnice, uložení obrázku. Úpravy povrchu ve 3D i shora, řez, plošina a jáma se svahy, kontrola povrchu s návrhy oprav. |
| **Prospektor** | Jedno okno pro výběr, strom celého výkresu, nastavení, nápovědu a průvodce novým povrchem. |
| **Export** | Povrch do LandXML 1.2 nebo DXF (3D plochy); body do textových souborů. |

Všechno je uložené ve výkrese (DWG/DXF) – žádné soubory navíc, žádná databáze.

![Prohlížeč 3D – povrch obarvený podle výšky](manual/img/3d.png)

![Prospektor – strom výkresu a tabulka bodů](manual/img/prospektor.png)

## Instalace

Každé vydání Terénu je sestavené pro jednu verzi Open CAD Studia (program
kontroluje, že obě strany používají stejný formát dat výkresu):

| Open CAD Studio | Terén |
|---|---|
| 2026.53 | 1.8.0 – 1.9.0 |
| 2026.52 | 1.7.0 – 1.7.1 |
| 2026.51 | 1.6.0 |
| 2026.49 | 1.5.1 – 1.5.2 |
| 2026.48 | 1.5.0 |
| 2026.47 | 1.4.0 – 1.4.2 |
| 2026.46 | 1.1.0 – 1.3.1 |
| 2026.45 | 1.0.2 – 1.0.9 |
| 2026.44 | 1.0.0 – 1.0.1 |

- **Správce pluginů** v Open CAD Studiu: vyhledejte *Terén* a klikněte
  Instalovat.
- **Ručně (Windows):** stáhněte `Teren-windows.zip` z
  [vydání](https://github.com/pabloxbezx/teren-ocs-plugin/releases),
  rozbalte ho a spusťte `nainstalovat.bat`. Plugin se zkopíruje do
  `%APPDATA%\OpenCADStudio\plugins\cz.fluvio.teren`.
- **Ze zdrojů:** `cargo build --release -p teren_plugin` (libovolná stabilní
  verze Rustu) a knihovnu spolu s `plugin/plugin.toml` zkopírujte do složky
  pluginů. `nainstalovat.bat` bez přiloženého `teren_plugin.dll` udělá
  totéž.

Jazyk: Prospektor › Nastavení › Jazyk / Language (automaticky, čeština,
angličtina), projeví se po novém spuštění. *Automaticky* = podle jazyka
Open CAD Studia, pak podle systému.

**Další jazyk** se přidá jen souborem `<kód>.txt` (např. `de.txt`): na
každém řádku `anglický text<TAB>překlad` nebo `anglický text = překlad`
(když text sám obsahuje ` = `, použijte tabulátor; `\n` = nový řádek,
`#` = poznámka). Soubor do `%APPDATA%\OpenCADStudio\teren_preklady\`
platí hned po novém spuštění, do složky `preklady/` v repozitáři se vloží
do pluginu při sestavení. Chybějící řádky zůstanou anglicky. Anglické
texty jsou v kódu druhým argumentem `tr("…", "…")`.

## Nápověda a připomínky

- **Manuál** (PDF): [česky](manual/Teren-manual-cs.pdf) ·
  [English](manual/Teren-manual-en.pdf); je přiložený i ke každému vydání.
- **V programu:** záložka Terén › Nápověda, v Prospektoru klávesa F1.
- **Chyba nebo něco chybí?**
  [Založte issue](https://github.com/pabloxbezx/teren-ocs-plugin/issues) –
  nejvíc pomůže krátký popis a malý vymyšlený soubor zaměření.

# Co je nového

## Verze 1.4.2

- **Oprava: Prospektor se při importu bodů zavřel.** V náhledu importu
  bod, jehož číslo už ve výkrese bylo daleko jinde, vyčerpal pluginu paměť.
  Mapka teď kreslí jen viditelnou část spojnice k duplicitě.

## Verze 1.4.1

- **Jednotná lokalizace**: každý text má českou i anglickou podobu přímo
  v kódu vedle sebe; asi 80 popisků, které byly jen česky (vlastnosti
  pohledu profilu a trasy, pásy, předlohy, role písma, chybové hlášky), má
  nově i angličtinu.
- **Jazyk podle Open CAD Studia** při volbě *Automaticky*.
- **Další jazyky souborem** – viz *Instalace*.

## Verze 1.4.0

- **Pro Open CAD Studio 2026.47.** Starší Terén se v něm nenačte; Terén
  1.4.0 zase nepoběží ve starších verzích Open CAD Studia.
- **Ctrl+Z uvnitř příkazu** vrátí poslední zadaný bod – u spojnice přes
  body, bodů pro nový povrch, výběru bodů, kreslení trasy a nivelety
  a přidávání vrcholů nivelety. Po skončení příkazu Ctrl+Z vrací výkres
  jako dřív.
- **Nativní body Open CAD Studia** (karta Civil) Terén čte: import bodů
  *Z výkresu* je ukáže s číslem, X, Y, Z a popisem a převede na body
  Terénu, ze kterých uděláte povrch Terénu. Nový nástroj *Povrch OCS
  z bodů OCS* z nich vytvoří nativní povrch Open CAD Studia (CREATESURFACE).
  Nativní body Terén zatím nezakládá ani neupravuje.
- Výběr ve výkrese se předává novým způsobem Open CAD Studia (rychlejší
  u velkých výběrů); úchopy trasy a Prospektor reagují stejně jako dřív.

## Verze 1.3.1

- **Editor trasy** – nový ukotvený panel (tlačítko *Editor trasy*):
  tabulka vrcholů s X, Y, typem oblouku (bez oblouku / kružnice /
  s přechodnicemi), R, přechodnicemi L1 a L2, parametrem A, úhlem
  a mezipřímkou – přepsaná hodnota se po chvíli zapíše do výkresu. Vybraný
  vrchol se přepíná lištou (Předchozí / Další, seznam) nebo klikem na úchop,
  ve výkrese se zvýrazní a *Ukázat ve výkrese* k němu přiblíží. Detail ukáže
  tečny T1 / T2, délky oblouku, A, odsazení p a staničení.
- **Přechodnice (klotoidy)** před i za obloukem, souměrné i nesouměrné,
  zadané délkou L nebo parametrem A. Hlavní body TP, PK, KP, PT se
  staničením. Úchop poloměru zvětšuje R i přechodnice úměrně.
- **Nástroje trasy** ve třech skupinách – Vrcholy (přidat, smazat, posunout
  přesně zadáním X,Y, prodloužit), Oblouky (vložit podle nastavení, změnit R,
  odstranit, do všech vrcholů) a Přechodnice (přidat, odebrat, všem
  obloukům). Když se oblouk nevejde, zkrátí se nejdřív přechodnice, pak
  i poloměr (dá se vypnout).
- **Kontrola trasy** v panelu: překryv oblouků s údajem o kolik metrů, malý
  poloměr, parametr A mimo R/3 až R, krátká mezipřímka; protisměrné oblouky
  s inflexním bodem přechodnic jsou v pořádku.
- **Hladiny anglicky** – `TER-PNT-…` (body), `TER-SRF-<povrch>-…` (povrchy),
  `TER-ALN-…` (trasy), `TER-PRF-…` (podélné profily), s českým popisem.
  Hladiny ze starších verzí se při otevření výkresu samy přejmenují (viz
  kapitola Hladiny).
- **Vzorový výkres** s anglickými jmény (Area 1–3, Alignment 1, Grade 1).

## Verze 1.3.0

- **Editor nivelety** – nový ukotvený panel (tlačítko *Editor nivelety*
  nebo klik na pohled profilu): tabulka vrcholů se staničením, výškou,
  typem oblouku, R | L | K, sklonem a délkou úseku – přepsaná hodnota se
  hned zapíše do výkresu. Detail vybraného vrcholu (výběr ze seznamu,
  tlačítky Předchozí / Další, úpravou řádku nebo klikem na vrchol v pohledu)
  ukazuje jen pole, která jdou vyplnit; vybraný vrchol se v pohledu
  zvýrazní a *Ukázat ve výkrese* k němu přiblíží.
- **Nástroje nivelety** ve třech skupinách – Vrcholy (přidat, smazat,
  zvednout / snížit vrchol i celou niveletu, vrchol na terén), Oblouky
  (vložit a odstranit oblouk klikáním na vrcholy, oblouky do všech vrcholů –
  podle *Nastavení oblouku při vložení*) a Úseky (změnit sklon, změnit
  délku, úsek bodem, prodloužit). Volba *Držet konec nivelety* určuje, zda
  se při změně úseku posune zbytek nivelety. Nové vrcholy jsou bez oblouku.
- **Zakružovací oblouk zadaný poloměrem R, délkou L nebo hodnotou K**
  (K = L / lom sklonu v %, jak je zvykem např. v 12d) – zbylé hodnoty se
  dopočtou; zadaná délka L se při změně sklonů drží. Námět z hlášení #2.
- **Typy oblouků:** parabola (výchozí), nesouměrná (L1 před a L2 za
  vrcholem) a kružnice. Oblouky sousedních vrcholů smí na sebe navazovat
  bez mezipřímky; překryv se hlásí s údajem, o kolik metrů.
- **Popis oblouků v pohledu** (R · L · K), vypíná se v panelu nebo ve stylu
  profilu. Tečnový polygon se kreslí jen u oblouků, niveleta je celá vidět.
- **Pás karet:** skupina Podélný profil jako u trasy – Podélný profil,
  Niveleta, Editor nivelety, nabídka *Vrcholy nivelety* a *Vlastnosti
  nivelety*. Režim přepočtu se přepíná v Prospektoru.

## Verze 1.2.0

- **Plynulejší práce.** Po změně výkresu se výkres stahuje jen jednou
  místo 5–7×, posun bodu potřebuje polovinu požadavků (bod i popisy jedním
  zápisem) a trasa i pohled profilu se při úpravě přepisují na místě –
  výběr a úchopy zůstávají.
- **Přepočet po dokončení úprav.** Nová nabídka *Přepočet* (pás karet
  i Prospektor): povrchy a profily se přepočítají hned, až po chvíli klidu
  (výchozí), nebo až na povel *Přepočítat teď*. Úprava nivelety svůj pohled
  překreslí vždy hned.
- **Velké výkresy bez pádu.** Vkládání po dávkách a kontrola velikosti
  přenosu: povrch z 20 000 bodů se vytvoří, a když je výkres na přenos
  příliš velký, Terén to srozumitelně ohlásí místo pádu.
- **Trojúhelníky ve 2D celé.** Síť povrchu se ve 2D kreslí se všemi
  hranami (Terén nastaví VSEDGESMOOTH 0).
- **Podélný profil ve výkresovém vzhledu:** písmo ISOCPEUR, záhlaví
  velkými písmeny, čísla v ose svislic, textové pásy v buňkách. Tři styly:
  *Jednoduchý – terén a pozemky*, *Vodovod a kanalizace* (pásy potrubí
  připravené, zatím bez dat) a *Terén a výkop*. Upravený terén se bere
  z nivelety; výchozí převýšení 1.
- **Editor vzhledu profilu** ve vlastním okně s živým náhledem (písma,
  čáry, pásy, nadpis, legenda) a v kartě pohledu výběr stylu, měřítka,
  převýšení a upraveného terénu.
- **Niveleta se při tahu chytá terénu** (uchopovací body).
- **Styly tras:** Netisk (šedá), Červená čerchovaná, Červená plná,
  Přímé červeně / oblouky modře (s rozkreslením oblouků).
- **Kreslení trasy:** výchozí poloměr 20 m; poloměr, který se mezi vrcholy
  nevejde, se zmenší na největší možný.
- **Nový vzorový výkres:** tři oblasti s vlastními skupinami bodů
  a povrchy, povinné spojnice, trasa s niveletou a podélný profil.

Trasy a podélné profily jsou dál rozpracované – vzhled a uložení ve výkrese
se ještě mohou měnit.

## Verze 1.1.0

- **Pro Open CAD Studio 2026.46.** Starší Terén se v něm nenačte; Terén
  1.1.0 zase nepoběží ve starších verzích Open CAD Studia.
- **Trasy a podélné profily – rozpracovaný koncept.** Nová část pluginu na
  pásu karet Terén: trasa z polylinie nebo kreslením vrcholů (přímky
  a oblouky, staničení, hlavní body), úpravy úchopy a v Editoru trasy,
  pohled podélného profilu s terénem z povrchů, niveleta a pásy pod
  a nad grafem. Funkce, vzhled i uložení ve výkrese se budou ještě měnit –
  zatím ji berte jako ukázku k vyzkoušení, ne jako hotový nástroj pro
  odevzdávanou dokumentaci. Manuál ji zatím nepopisuje.
- **Prospektor**: větev Trasy (trasy, jejich pohledy profilu a nivelety,
  přejmenování, staničení, styl, mazání), ve Vzhledu nové **Styly profilů**
  (vzhled a sada pásů, šablony obecná / vodovod a kanalizace / vodní toky)
  a **Styly tras** (staničení, popisy, barvy a tloušťky). Styly se ukládají
  do výkresu; změna stylu překreslí objekty, které ho používají.
- **Povrch jako síť**: trojúhelníky povrchu jsou v bloku jako síť místo
  tisíců 3D ploch – velký povrch se rychleji vkládá, ukládá i maže. Hrany
  na spojnicích a hranicích se kreslí v barvě jejich hladin.

## Verze 1.0.9

Prospektor podle odsouhlaseného náhledu:

- **Vzhled**: tmavé téma sladěné s Open CAD Studiem, karta s názvem, stavem
  a hlavními čísly na každé stránce (výkres, body, skupiny, povrchy, styly,
  kontrola), ikony z pásu karet na hlavních tlačítkách, modře jen hlavní akce.
- **Aktivní povrch v horní liště** (výběr se stavovou tečkou, u zastaralého ⟳).
- **Čísla česky**: desetinná čárka a mezera v tisících, v tabulce zarovnaná
  vpravo (v angličtině „18,240.50“).
- **Povrchy jako řádky** se stavem; zaškrtnutím víc povrchů se ukáže lišta
  hromadných úprav. **Skupina** má záložky Pravidla · Body · Export.
- **Ukládá se samo**: vyloučené kódy povrchu jako štítky, skupina a styly bez
  tlačítka Uložit; po uložení hláška s radou „vrátíte Ctrl+Z ve výkrese“.
- **Editor stylu bodu** s velkým živým náhledem.
- **Prázdný výkres** poradí další krok (Import bodů, Vytvořit stávající terén).
- **Klávesy**: Ctrl+F hledání, Alt+← zpět; v tabulce bodů šipky, Ctrl+A,
  Delete, Esc, Enter = ukázat ve výkrese, F2 = upravit buňku.
- **Kontrola zaměření**: podezřelé body v řádcích se štítkem odchylky,
  propojené s mapkou.

## Verze 1.0.8

- **Okno importu podle návrhu**: vlastní okno mimo Prospektor (jde posunout
  kamkoli, po otevření vyskočí dopředu). Úvodní volba zdroje s kartami a
  ikonami – kliknutím se otevře výběr souboru; přetažení souboru, Ctrl+V.
- Náhled souboru: pás s formátem, oddělovačem, kódováním, desetinnou čárkou
  a záhlavím (zalamuje se), karty počtů jako filtr, tabulka s výběrem role
  nad sloupci, mapka, duplicity a cíl; okno se už neroztahuje přes obrazovku.
- Tlačítko **Import bodů** otevře okno importu (místo dialogu souboru).
- Opraveno: při startu Open CAD Studia hláška „quad panel "teren" refused:
  plugin "" is not a loaded, alive plugin“ (#1).

## Verze 1.0.7

Přehlednější Prospektor:

- **Jedno okno místo režimů Výběr / Výkres / 3D.** Vlevo strom, vpravo
  podrobnosti; to, co je vybrané ve výkrese, je nahoře ve stromu
  (*Vybráno ve výkrese*). *Prohlédnout ve 3D* u povrchu otevře prohlížeč
  a tlačítkem vlevo nahoře se vrátíte do stromu.
- **Strom s ikonami a stavem**: stejné ikony jako na pásu karet, počty vpravo,
  tečka zelená = aktuální / oranžová = zastaralý, ★ = aktivní povrch.
  Zdroje povrchu (skupiny, hranice a díry, spojnice, objekty, úpravy) jsou
  přímo pod povrchem, styly bodů a povrchů na první úrovni.
- **Karta detailu**: název se stavem, hlavní čísla a nejčastější akce nahoře,
  další pod *⋯*. Povrch má záložky Přehled, Zdroje, Export a Upozornění;
  přejmenování přímo na kartě.
- **Tabulka bodů**: místo čtyř řádků hromadných akcí jedna lišta výběru
  (výška, kód, styl, skupina, přečíslování v nabídkách), filtr podle výšky,
  F2 upraví buňku.
- **Nastavení v kategoriích**, vysvětlivky v tooltipech, potvrzení před
  obnovením výchozích hodnot; okno může být *vždy navrchu* a *úzké* (nezakrývá
  výkres).
- Po smazání povrchu, skupiny, stylu nebo bodů hláška s tím, co se smazalo,
  a jak to vrátit (Ctrl+Z).
- **Panel Vlastnosti bodu** v doku (dřív *Bod Terénu*) ukazuje i aktivní
  povrch a jeho stav, s tlačítky *Přepočítat* a *Prohlédnout ve 3D*.
- Jednotné názvy s pásem karet (*Najít v Prospektoru*, *Prohlédnout ve 3D*,
  *Nastavit jako aktivní*, *Podle skupiny / kódu*…).

## Verze 1.0.6

- **Nový import bodů**: nad každým sloupcem výběr role (Číslo, Y, X, E, N, Z,
  Kód/popis, Ignorovat) místo výběru celého formátu; souhrnný pás s formátem,
  oddělovačem, kódováním, desetinnou čárkou a záhlavím (rozpoznáno / ručně).
- Počty načtených, nečitelných, podezřelých a duplicitních bodů – kliknutím
  filtr tabulky; chybná buňka je zvýrazněná přímo v tabulce, podezřelé body
  jde vyřadit.
- Kontrola S-JTSK: nabídne prohození Y/X nebo převod znaménka, upozorní na
  body daleko od ostatních. Mapka ukáže polohu bodů vůči bodům výkresu.
- Duplicitní čísla (v souboru i proti výkresu): přeskočit, přepsat,
  přečíslovat nebo importovat i tak. Opakovaný import téhož souboru body
  aktualizuje podle čísla.
- Při importu jde zvolit skupinu a styl bodů; nastavení se pamatuje, vlastní
  šablony formátu, poslední soubory.
- Nové zdroje: schránka (Ctrl+V), více souborů přetažením (každý do vlastní
  skupiny), Excel (výběr listu), LandXML (CgPoints), Trimble JobXML, Leica GSI
  a body nakreslené ve výkrese (POINT, bloky s atributy, texty výšek u značky).
- Kódování UTF-8, UTF-16, Windows-1250 i DOS 852; čísla s oddělovačem tisíců.

## Verze 1.0.5

- **Pás karet podle postupu práce**: Prospektor (Prospektor, Import bodů,
  Šablona výkresu, Nápověda) · Body zaměření · Povrch · Definice povrchu · Úpravy
  trojúhelníků · Výstupy. Velká tlačítka jen pro hlavní kroky, ostatní malá.
- **Přepínače Posun bodů a Povrch klik** jsou malé a jejich popisek ukazuje
  platný stav.
- **Nová tlačítka** pro funkce, které byly jen v Prospektoru: Srovnat body,
  Popisy na místo, Skupina z výběru, Přepočítat povrch, Zrušit úpravy povrchu,
  Prohlížeč 3D, Export bodů, Kontrola zaměření, Uložit tento výkres jako šablonu.
- *Najít v Prospektoru* se jmenuje *Ukázat v Prospektoru*.
- Nové ikony stylů povrchu (trojúhelníky, trojúhelníky + vrstevnice, spád),
  Smazat hranu, Návrh z 3D čar a další.

## Verze 1.0.4

- **Posun bodů úchopem**: tlačítko *Posun bodů* zapne na každém bodě vlastní
  úchop; tažením se bod (i se značkou a popisy) živě posune, jeden krok Zpět.
- **Panel Bod Terénu** v doku (tlačítko *Vlastnosti bodu*): číslo, výška,
  kód a styl vybraných bodů, přímo k úpravě.
- **Kurzorové menu (quad)**: záložka Terén u bodů a povrchů.
- Názvy objektů Terénu ve Vlastnostech i anglicky.
- **Povrch nejde vybrat kliknutím** (nově výchozí): klik projde přes trojúhelníky
  na body a popisy. Povrch se vybírá v Prospektoru; přepíná se na pásu karet
  (skupina Povrch), tlačítko ukazuje, co platí. Stejně se přepíná Posun bodů.
- Obsahuje i změny z 1.0.3 (samostatně nevydaná).

## Verze 1.0.3

- **Posun bodu tažením**: chyťte značku nebo popis bodu a přesuňte ho –
  přesune se celý bod (výška zůstane) a povrch se přepočítá. Volitelně
  (Nastavení) posunutím popisu jen odsunete popis; *Popisy na místo* ho vrátí.
- **Úprava v tabulce bodů**: dvojklik na číslo, kód nebo výšku, Enter uloží
  a skočí na další bod.
- **Hromadně**: vybraným bodům nastavit nebo přičíst výšku, nastavit kód.
- Ve výkresech z dřívějších verzí jednou klikněte na *Překreslit body*
  (Prospektor › Výkres), aby šly posouvat i popisy.

## Verze 1.0.2

- Pro Open CAD Studio **2026.45** (Terén 1.0.1 v něm nepoběží).

## Verze 1.0.1

- Ukázkový výkres, Zoom vše bez počátku souřadnic, tvary značek nezůstávají v počátku.

## Verze 1.0.0

- Pro Open CAD Studio **2026.44** (rozhraní pro pluginy 14). Plugin už
  nemusí být sestavený stejnou verzí Rustu jako Open CAD Studio – vydání
  obsahuje hotové knihovny pro Windows, Linux a macOS a Správce pluginů je
  nainstaluje sám.
- **Angličtina**: Prospektor › Nastavení › Jazyk / Language (automaticky,
  čeština, angličtina); projeví se po novém spuštění Open CAD Studia. Texty
  jsou v `preklady/en.txt`.
- **Ruční bod**: po kliknutí se otevře okno s výškou (návrh z povrchu nebo
  z předchozího bodu) a kódem.
- **Jeden krok Zpět**: import, přepočet, překreslení bodů, styl, šablona…
  se vrací jedním Ctrl+Z (dřív po kouscích).
- **Prohlížeč 3D**: barvu spojnic, obrysu, vrstevnic, bodů a hran
  trojúhelníků zvolíte čtverečkem vedle položky (pamatuje se); obrys a
  spojnice se zapínají zvlášť.
- Manuál PDF (česky a anglicky).

<details>
<summary><b>Starší verze (0.4 – 0.10.5)</b></summary>

### Verze 0.10.5

- **Značka bodu je blok**: každá značka (křížek, strom, šachta…) je jedno
  vložení bloku `TER_ZN_…` – jeden objekt, jeden úchop, menší výkres.
  Stávající výkres převedete tlačítkem *Překreslit body*.
- **Vlastní značka z bloku**: ve stylu bodu zvolte tvar *vlastní – blok
  výkresu* a vyberte blok (vložený nebo vytvořený ve výkrese). Základní bod
  bloku = poloha bodu, blok se zvětší na velikost značky ze stylu; barvu
  dává styl, když má blok barvu „podle bloku“.
- **Bod se vybírá celý** i ve výkrese otevřeném bez spuštění příkazu Terénu
  (dřív se klikem vybrala jen jedna část).
- **Rychlejší instalace**: knihovna DWG (acadrust) se sestavuje s nižší
  optimalizací – sestavení trvá jednotky minut místo desítek a bere méně
  paměti.

### Verze 0.10.4

- **Popisy bodů se nepřekrývají**: popis, který by zakryl jiný popis nebo
  značku, se odsune (vlevo, nahoru, dolů…) a k bodu vede vodicí čára.
  Vypíná se v Nastavení › Výkres a měřítko.
- **Náhled importu**: po výběru souboru Prospektor ukáže první řádky,
  rozpoznaný formát a oddělovač (dají se změnit), prvních 8 bodů a souhrn
  (chybné řádky, body mimo ČR, nesmyslné výšky, opakovaná čísla). Soubor jde
  také přetáhnout do okna. Náhled se dá vypnout.
- **Kontrola zaměření v mapce**: podezřelé body barevně (velikost podle
  odchylky), klik na bod ho ukáže ve výkrese.
- **Šablona výkresu**: Nastavení › Šablona výkresu nebo pás karet
  *Připravit výkres* – hladiny Terénu, značka bodu podle stylu, měřítko a
  styly ze šablony jedním kliknutím; *Uložit tento výkres jako šablonu*.
- Oprava: akce z Prospektoru, které spouštěly příkaz pluginu (měřítko, nový
  povrch ze zaměření, import), nic nedělaly – Open CAD Studio příkazy pluginu
  spuštěné z pluginu nepouští. Teď je provádí přímo Prospektor.

### Verze 0.10.3

- Pro Open CAD Studio **2026.43** (rozhraní pro pluginy verze 13, knihovna
  DWG acadrust 0.6.6). Starší Open CAD Studio 2026.42 tuto verzi nenačte –
  pro něj zůstává Terén 0.10.2.
- **Export povrchu** (detail povrchu v Prospektoru, pravé tlačítko na
  povrchu, pás karet „Export povrchu“):
  - **LandXML** (doporučeno) – výměnný formát povrchů: přesně tytéž
    trojúhelníky, body zaměření a obrys;
  - **DXF – 3D plochy** – každý trojúhelník jako 3DFACE; otevře ho každý CAD.
- **Značku bodu kreslí jen styl**: plugin nastaví ve
  výkrese PDMODE = 1, vlastní značka Open CADu se nekreslí. Styl Standard
  má malé kolečko. Body se symbolem jsou zase na hladině TER_BODY.
- **Bod se vybírá celý**: klik na značku, číslo, výšku nebo popis vybere
  bod i všechny jeho popisy – přesouvají se spolu; výšku a číslo upravíte
  v Prospektoru (Výběr).

### Oprava 0.10.2

- Bod se symbolem (strom, keř, sloup, šachta…) už pod symbolem nekreslí
  ještě svou značku (v 0.10.3 řešeno jinak – viz výše).

### Oprava 0.10.1

- **Ruční bod se ptá na výšku**: klikněte (nebo zadejte x,y), pak napište
  výšku a Enter. Samotný Enter vezme nabízenou výšku (z místa kliknutí,
  z povrchu, nebo jako předchozí bod). S předvolenou výškou se neptá.
- **Odebrat bod** odebere i bod přidaný nástrojem Přidat bod (rozhoduje
  pořadí úprav).
- Ikony stylů v Prospektoru jsou jasné i u nepoužitých stylů a dají se
  kliknout.
- Instalace najde Open CAD Studio i přes zástupce na ploše, kontroluje
  zadanou cestu a nespouští samoaktualizaci rustupu.

### Novinky ve verzi 0.10

- **Skupina bodů v nové podobě**: pravidla jako věty („mají kód T, PAT“,
  „mají číslo 1-50“, „jsou ze souboru …“) s počtem bodů u každého pravidla,
  volba *aspoň jedno pravidlo / všechna pravidla / všechny body*, vyloučení
  (kód, čísla, ručně vytvořené) a **ručně přidané a odebrané body**, které
  mají přednost před pravidly (i „+ z výběru ve výkrese“). Vpravo **náhled**
  bodů obarvený podle toho, proč do skupiny patří; klik na bod to vypíše.
- **Pravé tlačítko v Prospektoru**: nabídky u bodů, skupin, povrchů, stylů
  i u řádků tabulky bodů (ukázat, styl, do skupiny, smazat…). U povrchu:
  aktivní, přepočítat, 3D, styl, krok vrstevnic, přejmenovat, smazat.
- **Průvodce novým povrchem** (Nový povrch › Průvodce…, nebo pravým
  tlačítkem na Povrchy): jméno, skupiny, vyloučené kódy, max. hrana, styl,
  krok vrstevnic a náhled počtu bodů a výšek.
- **Nastavení na jednom místě** (uzel Nastavení ve stromu): měřítko, import,
  nové body, povrchy, kontrola zaměření, chování Prospektoru, obnovení
  výchozích hodnot.
- **Nápověda** (tlačítko Nápověda na pásu karet, v Prospektoru F1 nebo „?“):
  postupy, ovládání a slovníček; kroužek s otazníkem u pojmů ukáže vysvětlivku.
- Srozumitelnější názvy ve stromu: *Z čeho se povrch počítá*, *Spojnice –
  lomové hrany*, *Ruční úpravy trojúhelníků*.
- Hlášky říkají, co udělat (např. proč hranu nejde otočit, kde chybí body).
- Nástroj při prvním spuštění vypíše, co dělá a jak se ovládá (pás karet
  zatím neumí popisky – požadavek je v ZADOST_OCS.md).

### Novinky ve verzi 0.9.1

- **Nové ovládání prohlížeče 3D**: prostřední tlačítko otáčí kolem
  místa pod kurzorem (žlutý křížek), Ctrl + prostřední / pravé posouvá,
  Shift + prostřední zoomuje, kolečko přibližuje ke kurzoru a oddaluje od
  středu, dvojklik prostředním nebo F = celý povrch, dvojklik = vycentrovat
  místo, Ctrl + dvojklik = ukázat ve výkrese, šipky = otáčení po 15°
  (Shift 90°), Ctrl + šipky = posun, Z / Shift+Z = zoom, Ctrl+1 shora,
  Ctrl+7 izometrie. Pohledy od J/S/V/Z tlačítky i klikem na písmeno
  v kompasu. Svislá osa zůstává svislá.
- Prohlížeč se po změně povrchu **sám načte znovu**.
- **Uložit obrázek** z prohlížeče (PNG do složky výkresu).
- **Rychlejší úpravy povrchu** (otočit / smazat hranu…): přepočet po kliknutí
  potřebuje zhruba o třetinu méně požadavků na Open CAD Studio.
- **Vlastní krok vrstevnic** u povrchu (nabídka Vrstevnice → vlastní…).
- Volba **„Povrch nejde vybrat kliknutím“** (Prospektor → Povrchy): klik
  projde na body a popisy pod povrchem; povrch nejde omylem posunout ani
  smazat, vybírá se z Prospektoru.
- Styly povrchů ve stromu a v přehledu s ikonou a počtem použití.
- Prospektor po uložení stylu neodskočí z editoru stylu.
- Pojistka: když Open CAD Studio neohlásí konec příkazu, automatický
  přepočet a hlídání bodů se po 30 s rozběhnou samy.

### Novinky ve verzi 0.9

- Pro Open CAD Studio **2026.42** (rozhraní pro pluginy verze 10).
- Instalace si verzi Rustu zjistí sama z nainstalovaného Open CAD Studia.
- **Názvy objektů ve Vlastnostech**: „Bod zaměření“, „Značka bodu“, „Číslo
  bodu“, „Výška bodu“, „Popis bodu“, „Povrch TIN“. Body ze starších verzí
  název dostanou po *Překreslit body* (uzel Výkres), povrchy po přepočtu.

### Novinky ve verzi 0.8

- **Prohlížeč povrchu 3D** (Prospektor → záložka *3D*, nebo ve Výběru u povrchu
  *Prohlédnout 3D*): otáčení levým tlačítkem, posun pravým/prostředním, zoom
  kolečkem; převýšení ×1/×2/×5/×10; barvy podle výšky, jednobarevně nebo podle
  sklonu; hrany, body, vrstevnice, obrys a spojnice; výška a souřadnice pod
  kurzorem, dvojklik ukáže místo ve výkrese. Víc povrchů najednou (další
  poloprůhledně). Výkres se nemění.
- **Výběr se drží**: po změně stylu nebo přepočtu z Prospektoru i z pásu karet
  zůstane povrch / bod vybraný ve výkrese i v panelu Výběr.

### Oprava 0.7.1

- Při změně stylu bodu zůstávaly ve výkrese staré značky (hlavně značky ze
  starších verzí pluginu bez odkazu na bod). Nově se smažou všechny značky
  u bodu; značky bez bodu odklidí hlídání bodů, *Překreslit body* (uzel
  Výkres) nebo `TER_AKCE SROVNAT`.

### Novinky ve verzi 0.7

- **Prospektor má dva režimy**: *Výběr* a *Výkres* (přepínač vlevo nahoře).
  - **Výběr** ukazuje vlastnosti toho, na co kliknete ve výkrese. U bodu číslo,
    kód, výška, styl, skupiny a jestli je použit v povrchu; u více bodů společný
    styl a hromadné akce; u povrchu styl, vrstevnice, definice a statistika.
  - **Výkres** je strom celého výkresu jako dosud.
- **Odkud má bod styl**: ručně › podle kódu › podle skupiny › Standard – vidět
  ve Výběru i v tabulce bodů.
- **Aktivní povrch** je vždy vidět nahoře a jde přepnout; zastaralý jde rovnou
  přepočítat.
- Strom: ✔ aktuální / ⚠ zastaralý povrch, skryté povrchy šedě, počet skrytých
  bodů. Styly bodů rozdělené na **Popisy** a **Symboly**, s ikonou a počtem bodů,
  nepoužité šedě.
- Tabulka bodů: filtr podle skupiny a kódu, ikona stylu u každého bodu,
  sloupce jde skrýt.
- Kratší hlášky v příkazovém řádku (import i přepočet na jeden řádek,
  upozornění zvlášť).
- Uzel Výkres: postup **Jak na to** s odškrtáváním hotových kroků.

### Novinky ve verzi 0.6

- **Pás karet uklizen**: Prospektor · Body (Import, Nový bod, **Styl bodu**) ·
  Povrch (Nový povrch, **Styl povrchu**, Najít v Prospektoru) · Definice
  (Spojnice přes body, Přidat spojnici, Hranice, Díra) · Úpravy (6 velkých
  tlačítek) · Analýza (Výška v bodě). Formát a oddělovač importu jsou
  v Prospektoru (Body → Import bodů – formát), přepočet, mazání povrchu,
  vrstevnice a max. hrana u povrchu v Prospektoru, měřítko podle měřítka
  poznámek ve stavovém řádku. Staré příkazy (TER_PREPOCITAT, TER_SMAZAT,
  TER_MERITKO_500…) fungují dál z příkazového řádku.
- **Styl bodu** na pásu karet platí pro **vybrané body** – stačí kliknout na
  značku nebo popis bodu. *Podle skupiny / kódu* vrátí bodům automatický styl.
- **Styl povrchu** na pásu karet platí pro vybrané povrchy (jinak aktivní).
- **Symboly**: strom listnatý, strom jehličnatý, keř, sloup, hydrant, šachta,
  vpusť, šoupě (vestavěné styly i tvary značky ve vlastních stylech).
- **Styl podle kódu**: ve stylu bodů pole *pro kódy* (např. `STR, KER`).
  Pořadí: styl nastavený bodu → styl podle kódu → styl skupiny → Standard.
- Styl **Nezobrazovat** pro body (bod se přesune na vypnutou hladinu
  TER_BODY_SKRYTE, bez značky a popisu) i pro povrchy.
- **Úpravy povrchu se projeví hned** po kliknutí (otočit, přidat a smazat hranu,
  smazat trojúhelník, přidat a odebrat bod) – bez Enter a přepočtu; Enter příkaz
  ukončí.
- **Body hlídají svou grafiku**: po přesunu, smazání nebo kopírování bodu
  se značka a popisy samy srovnají (popisy smazaného bodu zmizí, přesunutý
  nebo zkopírovaný bod dostane popisy na novém místě). Ručně: `TER_AKCE SROVNAT`.
- **Prospektor sleduje výběr** (zaškrtávátko *sledovat výběr*): klik na bod
  nebo povrch ve výkrese ho rovnou ukáže v Prospektoru.
- Skupiny bodů: když je zaškrtnuto *všechny body*, ostatní kritéria se zašedí;
  jinak platí „stačí splnit jedno kritérium“.

### Novinky ve verzi 0.5

- **Styly bodů** (Prospektor → Styly → Styly bodů): značka (jen bod, křížek +/×,
  kolečko, kolečko s křížkem, čtverec, trojúhelník), velikost v mm na papíře,
  popisek (číslo nad výškou, vedle sebe, jen výška, jen číslo, nic), výška písma,
  desetinná místa a čárka, popis (kód), barvy. Náhled přímo v okně.
  Styl se přiřadí **skupině bodů** (pole Styl bodů) nebo **vybraným bodům**
  (tabulka bodů → Styl vybraných; tlačítko *Styl bodů* na pásu karet otevře
  Prospektor na bodech vybraných ve výkrese). Body bez stylu mají styl Standard.
- **Styly povrchů**: vrstevnice (zobrazit, krok vlastní nebo podle povrchu, barva
  a tloušťka vedlejších a hlavních), popis vrstevnic (hlavní / všechny / žádné,
  výška písma, rozestup, desetinná místa, barva), trojúhelníky, obrys,
  **šipky spádu**. Po uložení se povrchy s tímto stylem překreslí.
- Vestavěné styly jde upravit (úprava se uloží do výkresu) a vrátit k původnímu
  nastavení; vlastní styl vznikne tlačítkem *Kopírovat jako nový*.
- **Šablona stylů**: styly výkresu se uloží do profilu uživatele
  (`%APPDATA%\OpenCADStudio\teren_styly.txt`) a načtou do jiného výkresu.
- **Měřítko** se bere z měřítka poznámek vpravo dole ve stavovém řádku Open CAD
  Studia; při jeho změně se značky a popisy bodů i popisy vrstevnic překreslí
  samy. Nabídka Měřítko na pásu karet nastaví totéž.
- Kontrola zaměření: tlačítko *Smazat značky kontroly*.
- Okno Prospektoru si pamatuje polohu a velikost, jde zmenšit na úzký pruh
  (strom se pak přesune nad podrobnosti).

## Záložka Terén (verze 0.4)

**Prospektor** – vlastní okno se stromem výkresu:

- **Body** – tabulka všech bodů: řazení kliknutím na záhlaví, hledání, výběr
  (Ctrl/Shift), dvojklik = ukázat ve výkrese. Úprava čísla, výšky a popisu,
  přečíslování, smazání, nová skupina z vybraných, přidání/odebrání ze skupiny.
  Předvolby nových bodů (kód, výška).
- **Skupiny bodů** – „Všechny body“ a vlastní skupiny podle kódu, čísel a rozsahů
  (`1-50, 101`), původu (soubor importu nebo „(ručně)“), s vyloučením kódů a čísel.
  Každý import vytvoří skupinu „Import <soubor>“. Ze skupiny jde rovnou udělat
  povrch a body exportovat (PYXZD, PNEZD, PENZD…, mezera/čárka/středník/tab,
  Windows-1250 nebo UTF-8).
- **Povrchy** – nastavení, statistika a **Definice**: hranice a díry, spojnice,
  objekty výkresu, úpravy, skupiny bodů. Každou položku jde vypnout (zůstane ve
  výkrese, ale povrch ji nepoužije), ukázat nebo odebrat. Upozornění z přepočtu
  (křížení spojnic, úpravy bez účinku) mají vlastní uzel s tlačítkem Ukázat.
  V uzlu Povrchy jdou vybrané povrchy přepočítat nebo přestylovat najednou.
- **Najít výběr z výkresu** (také tlačítko *Najít v Prospektoru*) – vyberete ve
  výkrese bod, čáru nebo trojúhelník a strom skočí na odpovídající položku.
- **Kontrola zaměření** – podezřelé výšky bodů.

**Body**
- *Import bodů* – formát a oddělovač se rozpoznají automaticky; body dostanou
  skupinu podle souboru.
- *Nový bod* – ruční bod (klik nebo x,y,z; výška zadaná, předvolená, nebo
  z aktivního povrchu) a bod na povrchu. Čísla pokračují od nejvyššího.

**Povrch**
- *Nový povrch*: Stávající terén (skupina „Zaměření“ = všechny body kromě ručně
  vytvořených), Návrh (z vybraných 3D čar), **Z naklikaných bodů** (body se
  uloží do nové skupiny a povrch s automatickým přepočtem vznikne po Enter;
  znovu kliknutý poslední bod = zpět), další povrch.
- *Objekty výkresu* (v Prospektoru u povrchu): body, bloky (výška z vložení),
  čáry a křivky, 3D plochy; volitelně „zachovat hrany“ (čáry jako spojnice).
  Objekty zůstanou na svých hladinách, při jejich změně se povrch přepočítá.

**Definice, Zobrazení, Úpravy, Analýza** – jako ve verzi 0.3 (spojnice přes body,
hranice, díry, styly, vrstevnice, měřítko, otočit/přidat/smazat hranu, výška v bodě).

Nastavení (formát importu, měřítko, vyloučené kódy, práh kontroly, kód a výška
nových bodů) se pamatuje v `%APPDATA%\OpenCADStudio\teren_nastaveni.txt`.

</details>

# Pro pokročilé

## Jak je to uloženo ve výkrese
- bod: POINT s XDATA `TEREN_BOD` (číslo, popis, soubor importu, vlastní styl);
  značka a popisy bodu jsou na hladinách `TER-PNT-SYMBOL`, `TER-PNT-NUMBER`,
  `TER-PNT-ELEVATION`, `TER-PNT-DESCRIPTION`
- styly: pomocné body na vypnuté hladině `TER-STYLES` (nemazat)
- skupina bodů: pomocný bod na vypnuté hladině `TER-PNT-GROUPS` (nemazat)
- povrch: blok `TER_POVRCH_<ID>`, definice v XDATA `TEREN_POVRCH` na jeho vložení
  (skupiny, vypnuté položky, úpravy, nastavení); hladiny `TER-SRF-<ID>-…`
- objekty výkresu v povrchu nesou v XDATA, ke kterým povrchům patří
- výkresy z verze 0.3 se převedou samy (povrch bere skupinu „Všechny body“)

## Hladiny

Hladiny mají anglické názvy `TER-<druh>-<prvek>`, aby jim rozuměli i uživatelé
v jiných zemích; popis hladiny je česky (v anglickém Open CAD Studiu anglicky).
Výkresy ze starších verzí (hladiny `TER_…`, `TRA_…`) se při první práci
s výkresem přejmenují samy, objekty na nich zůstanou.

| Hladina | Obsah | Dřív |
|---|---|---|
| `TER-PNT` | body | `TER_BODY` |
| `TER-PNT-SYMBOL` / `-NUMBER` / `-ELEVATION` / `-DESCRIPTION` | značka, číslo, výška, popis bodu | `TER_BODY_ZNACKA` / `_CISLO` / `_VYSKA` / `_POPIS` |
| `TER-PNT-HIDDEN` | skryté body (vypnutá) | `TER_BODY_SKRYTE` |
| `TER-PNT-GROUPS`, `TER-STYLES` | definice skupin a stylů (vypnuté, nemazat) | `TER_SKUPINY`, `TER_STYLY` |
| `TER-CHECK` | značky kontroly zaměření | `TER_KONTROLA` |
| `TER-SRF-<ID>` | povrch | `TER_<ID>` |
| `TER-SRF-<ID>-TIN` | trojúhelníková síť | `TER_<ID>_TIN` |
| `TER-SRF-<ID>-CONTOUR-MAJOR` / `-MINOR` | hlavní / vedlejší vrstevnice | `_VRST_HLAVNI` / `_VRST_VEDLEJSI` |
| `TER-SRF-<ID>-LABEL`, `-OUTLINE`, `-SLOPE` | popis vrstevnic, obrys, šipky spádu | `_POPIS`, `_OBRYS`, `_SPAD` |
| `TER-SRF-<ID>-BREAKLINE`, `-BOUNDARY`, `-HOLE`, `-EDIT` | spojnice, hranice, díry, úpravy | `_SPOJNICE`, `_HRANICE`, `_DIRY`, `_UPRAVY` |
| `TER-SRF-HIDDEN` | skryté povrchy (vypnutá) | `TER_POVRCH_SKRYTY` |
| `TER-ALN` | trasy | `TRA_TRASY` |
| `TER-ALN-CENTERLINE`, `-STATIONING`, `-KEY-POINTS`, `-TANGENTS` | osa, staničení, hlavní body, tečnový polygon | `TRA_OSA`, `TRA_STANICENI`, `TRA_HLAVNI_BODY`, `TRA_POLYGON` |
| `TER-ALN-NOPLOT` | netisknutelná část trasy | `TRA_NETISK` |
| `TER-PRF` | podélné profily | `TRA_POHLED` |
| `TER-PRF-FRAME`, `-GRID`, `-LABEL`, `-BANDS` | rám, mřížka, popisy, pásy | `TRA_POHLED_RAM`, `_MRIZKA`, `_POPIS`, `_PASY` |
| `TER-PRF-GROUND` | terén v profilu | `TRA_PROFIL_TEREN` |
| `TER-PRF-GRADE`, `-GRADE-TANGENTS` | niveleta, její tečnový polygon | `TRA_PROFIL_NIVELETA`, `_POLYGON` |

## Příkaz TER_AKCE
Akce Prospektoru jdou spustit i z příkazové řádky (pro skripty), např.
`TER_AKCE PREHLED`, `TER_AKCE SKUPINA id=T;jmeno=Terén;kody=T`,
`TER_AKCE POVRCH_ZE_SKUPINY T Terén`, `TER_AKCE EXPORT * PYXZD C:\body.txt`.

# Výpočetní jádro

Samostatná knihovna v Rustu pro terén: COGO body → TIN povrch → vrstevnice.
Nezávisí na Open CAD Studiu; plugin je jen tenká vrstva nad ní.
Pro kontrolu výsledků je přiložen program `teren`, který zapisuje DXF.

## Formát bodů

Formát se zadává písmeny v pořadí sloupců (výchozí `PNEZD`, oddělovač mezera):

| písmeno | sloupec |
|---|---|
| P | číslo bodu |
| N, E | souřadnice výkresu (záporné S-JTSK) |
| Y, X | S-JTSK kladné od geodeta – převede se na E = −Y, N = −X |
| Z | výška |
| D | popis; kód = první slovo popisu |
| - | sloupec se přeskočí |

Příklady: `PNEZD`, `PENZD`, `PYXZD` (geodet), `ENZ`, `P-NEZD`.
Oddělovače: `mezera`, `carka`, `strednik`, `tab`. Desetinná čárka se přijme,
pokud čárka není oddělovač. Soubor může být v UTF-8 i Windows-1250.
Řádky začínající `#` se ignorují.

## Program pro příkazový řádek

```
cargo build --release
target/release/teren zamereni.txt --vyloucit STR --max-hrana 40 --interval 0.5 --hlavni 2.5
```

Další volby: `--format`, `--oddelovac`, `--hlavicka N`, `--kody T,DNO`,
`--vyska-textu 0.5`, `--bez-popisu`, `--bez-tin`, `-v vystup.dxf`
(`teren --help` vypíše vše).

Hladiny v DXF: `TER-PNT`, `TER-PNT-NUMBER`, `TER-PNT-ELEVATION`, `TER-PNT-DESCRIPTION`,
`TER-SRF-TIN`, `TER-SRF-CONTOUR-MAJOR`, `TER-SRF-CONTOUR-MINOR`.

## Licence

GPL-3.0-only.
