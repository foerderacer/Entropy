# Formelfunktionen

Stand der Rust-Portierung (`crates/core/src/formula/formulajs/`) gegenueber der im
Original benutzten Bibliothek @formulajs/formulajs 4.6.1 (`setFunctions(formulajs)`).

Unbekannte Funktionen liefern wie im Original `#NAME?`. Namen werden wie im Original
ueber die Exporte von formulajs aufgeloest: `STDEV.S` ist aufrufbar, `STDEV` (im Original
ein Objekt, keine Funktion) liefert `#NAME?`. `IF`, `TRUE`, `FALSE`, `IFERROR` und `IFNA`
wertet die Engine selbst aus.

Die Werte sind mit der Original-Engine verglichen (`crates/core/src/formula/testdata/formulajs-fixture.json`,
363 Formeln, Test `formula::tests::formulajs_vergleichswerte`; dazu ab 1.0.5
`formulajs-fixture-1-0-5.json`, 607 Formeln fuer Technik, Datenbank und Wertpapiere, Test
`formula::tests::formulajs_vergleichswerte_1_0_5`; Toleranz 1e-9, auch fuer komplexe Zahlen als Text).

## Umgesetzt

446 Namen (einschliesslich der Alt-Namen von formulajs wie `NORMDIST`, `CHIDIST`, `STDEVS`).


### Information (14)

`ERROR.TYPE`, `ISBLANK`, `ISERR`, `ISERROR`, `ISEVEN`, `ISLOGICAL`, `ISNA`, `ISNONTEXT`, `ISNUMBER`, `ISODD`, `ISTEXT`, `N`, `NA`, `TYPE`

### Logik (11)

`AND`, `FALSE`, `IF`, `IFERROR`, `IFNA`, `IFS`, `NOT`, `OR`, `SWITCH`, `TRUE`, `XOR`

### Nachschlagen (20)

`CHOOSE`, `CHOOSECOLS`, `CHOOSEROWS`, `COLUMN`, `COLUMNS`, `DROP`, `EXPAND`, `HLOOKUP`, `HSTACK`, `INDEX`, `LOOKUP`, `MATCH`, `ROW`, `ROWS`, `SORT`, `TAKE`, `TRANSPOSE`, `UNIQUE`, `VLOOKUP`, `VSTACK`

### Text (28)

`CHAR`, `CLEAN`, `CODE`, `CONCAT`, `CONCATENATE`, `DOLLAR`, `EXACT`, `FIND`, `FIXED`, `LEFT`, `LEN`, `LOWER`, `MID`, `NUMBERVALUE`, `PROPER`, `REPLACE`, `REPT`, `RIGHT`, `SEARCH`, `SUBSTITUTE`, `T`, `TEXT`, `TEXTJOIN`, `TRIM`, `UNICHAR`, `UNICODE`, `UPPER`, `VALUE`

### Mathematik (83)

`ABS`, `ACOS`, `ACOSH`, `ACOT`, `ACOTH`, `AGGREGATE`, `ARABIC`, `ASIN`, `ASINH`, `ATAN`, `ATAN2`, `ATANH`, `BASE`, `CEILING`, `CEILING.MATH`, `CEILING.PRECISE`, `CEILINGMATH`, `CEILINGPRECISE`, `COMBIN`, `COMBINA`, `COS`, `COSH`, `COT`, `COTH`, `CSC`, `CSCH`, `DECIMAL`, `DEGREES`, `EVEN`, `EXP`, `FACT`, `FACTDOUBLE`, `FLOOR`, `FLOOR.MATH`, `FLOOR.PRECISE`, `FLOORMATH`, `FLOORPRECISE`, `GCD`, `INT`, `ISO.CEILING`, `ISO.CEILING.MATH`, `ISO.CEILING.PRECISE`, `LCM`, `LN`, `LOG`, `LOG10`, `MMULT`, `MOD`, `MROUND`, `MULTINOMIAL`, `MUNIT`, `ODD`, `PI`, `POWER`, `PRODUCT`, `QUOTIENT`, `RADIANS`, `RAND`, `RANDBETWEEN`, `ROMAN`, `ROUND`, `ROUNDDOWN`, `ROUNDUP`, `SEC`, `SECH`, `SERIESSUM`, `SIGN`, `SIN`, `SINH`, `SQRT`, `SQRTPI`, `SUBTOTAL`, `SUM`, `SUMIF`, `SUMIFS`, `SUMPRODUCT`, `SUMSQ`, `SUMX2MY2`, `SUMX2PY2`, `SUMXMY2`, `TAN`, `TANH`, `TRUNC`

### Statistik (166)

`AVEDEV`, `AVERAGE`, `AVERAGEA`, `AVERAGEIF`, `AVERAGEIFS`, `BETA.DIST`, `BETA.INV`, `BETADIST`, `BETAINV`, `BINOM.DIST`, `BINOM.DIST.RANGE`, `BINOM.INV`, `BINOMDIST`, `BINOMDIST.RANGE`, `CHIDIST`, `CHIDIST.RT`, `CHIDISTRT`, `CHIINV`, `CHIINV.RT`, `CHIINVRT`, `CHISQ.DIST`, `CHISQ.DIST.RT`, `CHISQ.INV`, `CHISQ.INV.RT`, `CHISQ.TEST`, `CHITEST`, `CONFIDENCE.NORM`, `CONFIDENCE.T`, `CORREL`, `COUNT`, `COUNTA`, `COUNTBLANK`, `COUNTIF`, `COUNTIFS`, `COVAR`, `COVARIANCE.P`, `COVARIANCE.S`, `COVARIANCEP`, `COVARIANCES`, `CRITBINOM`, `DEVSQ`, `EXPON.DIST`, `EXPONDIST`, `F.DIST`, `F.DIST.RT`, `F.INV`, `F.INV.RT`, `F.TEST`, `FDIST`, `FDIST.RT`, `FDISTRT`, `FINV`, `FINV.RT`, `FINVRT`, `FISHER`, `FISHERINV`, `FORECAST`, `FREQUENCY`, `FTEST`, `GAMMA`, `GAMMA.DIST`, `GAMMA.INV`, `GAMMADIST`, `GAMMAINV`, `GAMMALN`, `GAMMALN.PRECISE`, `GAMMALNPRECISE`, `GAUSS`, `GEOMEAN`, `GROWTH`, `HARMEAN`, `HYPGEOM.DIST`, `HYPGEOMDIST`, `INTERCEPT`, `KURT`, `LARGE`, `LINEST`, `LOGEST`, `LOGINV`, `LOGNORM.DIST`, `LOGNORM.INV`, `LOGNORMDIST`, `LOGNORMINV`, `MAX`, `MAXA`, `MAXIFS`, `MEDIAN`, `MIN`, `MINA`, `MINIFS`, `MODE.MULT`, `MODE.SNGL`, `MODEMULT`, `MODESNGL`, `NEGBINOM.DIST`, `NEGBINOMDIST`, `NORM.DIST`, `NORM.INV`, `NORM.S.DIST`, `NORM.S.INV`, `NORMDIST`, `NORMINV`, `NORMSDIST`, `NORMSINV`, `PEARSON`, `PERCENTILE.EXC`, `PERCENTILE.INC`, `PERCENTILEEXC`, `PERCENTILEINC`, `PERCENTRANK.EXC`, `PERCENTRANK.INC`, `PERCENTRANKEXC`, `PERCENTRANKINC`, `PERMUT`, `PERMUTATIONA`, `PHI`, `POISSON.DIST`, `POISSONDIST`, `PROB`, `QUARTILE.EXC`, `QUARTILE.INC`, `QUARTILEEXC`, `QUARTILEINC`, `RANK.AVG`, `RANK.EQ`, `RANKAVG`, `RANKEQ`, `RSQ`, `SKEW`, `SKEW.P`, `SKEWP`, `SLOPE`, `SMALL`, `STANDARDIZE`, `STDEV.P`, `STDEV.S`, `STDEVA`, `STDEVP`, `STDEVPA`, `STDEVS`, `STEYX`, `T.DIST`, `T.DIST.2T`, `T.DIST.RT`, `T.INV`, `T.INV.2T`, `T.TEST`, `TDIST`, `TDIST.2T`, `TDIST.RT`, `TDISTRT`, `TINV`, `TINV.2T`, `TREND`, `TRIMMEAN`, `TTEST`, `VAR.P`, `VAR.S`, `VARA`, `VARP`, `VARPA`, `VARS`, `WEIBULL.DIST`, `WEIBULLDIST`, `Z.TEST`, `ZTEST`

### Datum und Uhrzeit (27)

`DATE`, `DATEDIF`, `DATEVALUE`, `DAY`, `DAYS`, `DAYS360`, `EDATE`, `EOMONTH`, `HOUR`, `ISOWEEKNUM`, `MINUTE`, `MONTH`, `NETWORKDAYS`, `NETWORKDAYS.INTL`, `NETWORKDAYSINTL`, `NOW`, `SECOND`, `TIME`, `TIMEVALUE`, `TODAY`, `WEEKDAY`, `WEEKNUM`, `WORKDAY`, `WORKDAY.INTL`, `WORKDAYINTL`, `YEAR`, `YEARFRAC`

### Finanzen (26)

`CUMIPMT`, `CUMPRINC`, `DB`, `DDB`, `DOLLARDE`, `DOLLARFR`, `EFFECT`, `FV`, `FVSCHEDULE`, `IPMT`, `IRR`, `ISPMT`, `MIRR`, `NOMINAL`, `NPER`, `NPV`, `PDURATION`, `PMT`, `PPMT`, `PV`, `RATE`, `RRI`, `SLN`, `SYD`, `XIRR`, `XNPV`

### Technik (52, ab 1.0.5)

`BESSELI`, `BESSELJ`, `BESSELK`, `BESSELY`, `BIN2DEC`, `BIN2HEX`, `BIN2OCT`, `BITAND`, `BITLSHIFT`, `BITOR`, `BITRSHIFT`, `BITXOR`, `COMPLEX`, `CONVERT`, `DEC2BIN`, `DEC2HEX`, `DEC2OCT`, `DELTA`, `ERF`, `ERFC`, `GESTEP`, `HEX2BIN`, `HEX2DEC`, `HEX2OCT`, `IMABS`, `IMAGINARY`, `IMARGUMENT`, `IMCONJUGATE`, `IMCOS`, `IMCOSH`, `IMCOT`, `IMCSC`, `IMCSCH`, `IMDIV`, `IMEXP`, `IMLN`, `IMLOG10`, `IMLOG2`, `IMPOWER`, `IMPRODUCT`, `IMREAL`, `IMSEC`, `IMSECH`, `IMSIN`, `IMSINH`, `IMSQRT`, `IMSUB`, `IMSUM`, `IMTAN`, `OCT2BIN`, `OCT2DEC`, `OCT2HEX`

### Datenbank (12, ab 1.0.5)

`DAVERAGE`, `DCOUNT`, `DCOUNTA`, `DGET`, `DMAX`, `DMIN`, `DPRODUCT`, `DSTDEV`, `DSTDEVP`, `DSUM`, `DVAR`, `DVARP`

Wie in formulajs (und damit in 1.0.4) wird die Datenbank spaltenweise gelesen; Ergebnisse
weichen deshalb teils von Excel ab.

### Wertpapiere (7, ab 1.0.5)

`ACCRINT`, `COUPDAYS`, `DISC`, `PRICEDISC`, `TBILLEQ`, `TBILLPRICE`, `TBILLYIELD`

Wie in formulajs liest `ACCRINT` Zahlen als Millisekunden seit 1970; Datumstexte funktionieren.

## Bekannte Abweichungen

- Datum/Uhrzeit rechnen ohne Zeitzone (wie Excel). Das Original rechnete in der Ortszeit und lieferte dabei an Sommerzeit-Grenzen und bei ISO-Datumstexten falsche Werte (Berlin: `DATEVALUE("2020-01-15")` = 43845,0417). `NOW`/`TODAY` liefern ab 1.0.5 die Ortszeit des Rechners. Texte werden mit einem vereinfachten Nachbau des V8-Datumsparsers gelesen.
- `RAND`/`RANDBETWEEN` nutzen einen eigenen Zufallsgenerator (xorshift) statt `Math.random`.
- Ungueltige Datumsergebnisse (im Original `NaN`) werden zu `#NUM!`.
- `XIRR` bricht nach 100000 Newton-Schritten ab (Original ohne Grenze).
- `localeCompare` (Sortierung in `SORT`, Vergleiche der Engine) ist eine Naeherung der ICU-Sortierung.
