//! An HTML5-oriented tokenizer and forgiving tree builder for Foren's
//! rendering engine. The tokenizer implements the HTML input preprocessing
//! and character-reference rules, raw-text/RCDATA/script-escaped states,
//! bogus comments, CDATA in foreign content and HTML-aware self-closing and
//! namespace tracking. The tree builder implements the common HTML5
//! insertion modes: optional end tags, table insertion modes with foster
//! parenting, select, template markers, adoption-agency-style formatting
//! reconstruction/reparenting and foreign (SVG/MathML) content rules.

use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub attrs: Vec<(String, Option<String>)>,
    pub self_closing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Doctype(String),
    StartTag(Tag),
    EndTag(String),
    Comment(String),
    Text(String),
}

pub fn tokenize(input: &str) -> Vec<Token> {
    Tokenizer::new(input).collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RawKind {
    Raw,
    Rcdata,
    Plaintext,
}

fn raw_kind_for_tag(name: &str) -> Option<RawKind> {
    match name {
        "title" | "textarea" => Some(RawKind::Rcdata),
        "script" | "style" | "xmp" | "iframe" | "noembed" | "noframes" => Some(RawKind::Raw),
        "plaintext" => Some(RawKind::Plaintext),
        _ => None,
    }
}

/// HTML5 input stream preprocessing: normalize CRLF/CR to LF and replace NUL
/// with U+FFFD across the whole input (markup, attributes, comments, raw).
fn preprocess_input(input: &str) -> Cow<'_, str> {
    if !input.contains('\r') && !input.contains('\0') {
        return Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push('\n');
            }
            '\0' => out.push('\u{FFFD}'),
            _ => out.push(c),
        }
    }
    Cow::Owned(out)
}

#[inline]
fn is_html_ws_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ')
}

#[inline]
fn is_html_ws_byte(b: u8) -> bool {
    matches!(b, b'\t' | b'\n' | b'\x0C' | b'\r' | b' ')
}

#[inline]
fn is_ascii_ws_str(text: &str) -> bool {
    text.bytes().all(is_html_ws_byte)
}

/// HTML elements that never have children/end tags. Includes the legacy
/// void elements (`basefont`, `bgsound`, `frame`, `keygen`) for serialization
/// and tree building.
pub const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "keygen", "link", "meta", "param", "source", "track", "wbr",
];

// ---------------------------------------------------------------------------
// Character references
// ---------------------------------------------------------------------------

/// Named character references from the HTML5 spec (2231 entries), sorted by name.
/// Names include the trailing `;` except for the 106 legacy references that may/// appear without one.
static NAMED_ENTITIES: &[(&str, &str)] = &[
    ("AElig", "Æ"),
    ("AElig;", "Æ"),
    ("AMP", "&"),
    ("AMP;", "&"),
    ("Aacute", "Á"),
    ("Aacute;", "Á"),
    ("Abreve;", "Ă"),
    ("Acirc", "Â"),
    ("Acirc;", "Â"),
    ("Acy;", "А"),
    ("Afr;", "𝔄"),
    ("Agrave", "À"),
    ("Agrave;", "À"),
    ("Alpha;", "Α"),
    ("Amacr;", "Ā"),
    ("And;", "⩓"),
    ("Aogon;", "Ą"),
    ("Aopf;", "𝔸"),
    ("ApplyFunction;", "⁡"),
    ("Aring", "Å"),
    ("Aring;", "Å"),
    ("Ascr;", "𝒜"),
    ("Assign;", "≔"),
    ("Atilde", "Ã"),
    ("Atilde;", "Ã"),
    ("Auml", "Ä"),
    ("Auml;", "Ä"),
    ("Backslash;", "∖"),
    ("Barv;", "⫧"),
    ("Barwed;", "⌆"),
    ("Bcy;", "Б"),
    ("Because;", "∵"),
    ("Bernoullis;", "ℬ"),
    ("Beta;", "Β"),
    ("Bfr;", "𝔅"),
    ("Bopf;", "𝔹"),
    ("Breve;", "˘"),
    ("Bscr;", "ℬ"),
    ("Bumpeq;", "≎"),
    ("CHcy;", "Ч"),
    ("COPY", "©"),
    ("COPY;", "©"),
    ("Cacute;", "Ć"),
    ("Cap;", "⋒"),
    ("CapitalDifferentialD;", "ⅅ"),
    ("Cayleys;", "ℭ"),
    ("Ccaron;", "Č"),
    ("Ccedil", "Ç"),
    ("Ccedil;", "Ç"),
    ("Ccirc;", "Ĉ"),
    ("Cconint;", "∰"),
    ("Cdot;", "Ċ"),
    ("Cedilla;", "¸"),
    ("CenterDot;", "·"),
    ("Cfr;", "ℭ"),
    ("Chi;", "Χ"),
    ("CircleDot;", "⊙"),
    ("CircleMinus;", "⊖"),
    ("CirclePlus;", "⊕"),
    ("CircleTimes;", "⊗"),
    ("ClockwiseContourIntegral;", "∲"),
    ("CloseCurlyDoubleQuote;", "”"),
    ("CloseCurlyQuote;", "’"),
    ("Colon;", "∷"),
    ("Colone;", "⩴"),
    ("Congruent;", "≡"),
    ("Conint;", "∯"),
    ("ContourIntegral;", "∮"),
    ("Copf;", "ℂ"),
    ("Coproduct;", "∐"),
    ("CounterClockwiseContourIntegral;", "∳"),
    ("Cross;", "⨯"),
    ("Cscr;", "𝒞"),
    ("Cup;", "⋓"),
    ("CupCap;", "≍"),
    ("DD;", "ⅅ"),
    ("DDotrahd;", "⤑"),
    ("DJcy;", "Ђ"),
    ("DScy;", "Ѕ"),
    ("DZcy;", "Џ"),
    ("Dagger;", "‡"),
    ("Darr;", "↡"),
    ("Dashv;", "⫤"),
    ("Dcaron;", "Ď"),
    ("Dcy;", "Д"),
    ("Del;", "∇"),
    ("Delta;", "Δ"),
    ("Dfr;", "𝔇"),
    ("DiacriticalAcute;", "´"),
    ("DiacriticalDot;", "˙"),
    ("DiacriticalDoubleAcute;", "˝"),
    ("DiacriticalGrave;", "`"),
    ("DiacriticalTilde;", "˜"),
    ("Diamond;", "⋄"),
    ("DifferentialD;", "ⅆ"),
    ("Dopf;", "𝔻"),
    ("Dot;", "¨"),
    ("DotDot;", "⃜"),
    ("DotEqual;", "≐"),
    ("DoubleContourIntegral;", "∯"),
    ("DoubleDot;", "¨"),
    ("DoubleDownArrow;", "⇓"),
    ("DoubleLeftArrow;", "⇐"),
    ("DoubleLeftRightArrow;", "⇔"),
    ("DoubleLeftTee;", "⫤"),
    ("DoubleLongLeftArrow;", "⟸"),
    ("DoubleLongLeftRightArrow;", "⟺"),
    ("DoubleLongRightArrow;", "⟹"),
    ("DoubleRightArrow;", "⇒"),
    ("DoubleRightTee;", "⊨"),
    ("DoubleUpArrow;", "⇑"),
    ("DoubleUpDownArrow;", "⇕"),
    ("DoubleVerticalBar;", "∥"),
    ("DownArrow;", "↓"),
    ("DownArrowBar;", "⤓"),
    ("DownArrowUpArrow;", "⇵"),
    ("DownBreve;", "̑"),
    ("DownLeftRightVector;", "⥐"),
    ("DownLeftTeeVector;", "⥞"),
    ("DownLeftVector;", "↽"),
    ("DownLeftVectorBar;", "⥖"),
    ("DownRightTeeVector;", "⥟"),
    ("DownRightVector;", "⇁"),
    ("DownRightVectorBar;", "⥗"),
    ("DownTee;", "⊤"),
    ("DownTeeArrow;", "↧"),
    ("Downarrow;", "⇓"),
    ("Dscr;", "𝒟"),
    ("Dstrok;", "Đ"),
    ("ENG;", "Ŋ"),
    ("ETH", "Ð"),
    ("ETH;", "Ð"),
    ("Eacute", "É"),
    ("Eacute;", "É"),
    ("Ecaron;", "Ě"),
    ("Ecirc", "Ê"),
    ("Ecirc;", "Ê"),
    ("Ecy;", "Э"),
    ("Edot;", "Ė"),
    ("Efr;", "𝔈"),
    ("Egrave", "È"),
    ("Egrave;", "È"),
    ("Element;", "∈"),
    ("Emacr;", "Ē"),
    ("EmptySmallSquare;", "◻"),
    ("EmptyVerySmallSquare;", "▫"),
    ("Eogon;", "Ę"),
    ("Eopf;", "𝔼"),
    ("Epsilon;", "Ε"),
    ("Equal;", "⩵"),
    ("EqualTilde;", "≂"),
    ("Equilibrium;", "⇌"),
    ("Escr;", "ℰ"),
    ("Esim;", "⩳"),
    ("Eta;", "Η"),
    ("Euml", "Ë"),
    ("Euml;", "Ë"),
    ("Exists;", "∃"),
    ("ExponentialE;", "ⅇ"),
    ("Fcy;", "Ф"),
    ("Ffr;", "𝔉"),
    ("FilledSmallSquare;", "◼"),
    ("FilledVerySmallSquare;", "▪"),
    ("Fopf;", "𝔽"),
    ("ForAll;", "∀"),
    ("Fouriertrf;", "ℱ"),
    ("Fscr;", "ℱ"),
    ("GJcy;", "Ѓ"),
    ("GT", ">"),
    ("GT;", ">"),
    ("Gamma;", "Γ"),
    ("Gammad;", "Ϝ"),
    ("Gbreve;", "Ğ"),
    ("Gcedil;", "Ģ"),
    ("Gcirc;", "Ĝ"),
    ("Gcy;", "Г"),
    ("Gdot;", "Ġ"),
    ("Gfr;", "𝔊"),
    ("Gg;", "⋙"),
    ("Gopf;", "𝔾"),
    ("GreaterEqual;", "≥"),
    ("GreaterEqualLess;", "⋛"),
    ("GreaterFullEqual;", "≧"),
    ("GreaterGreater;", "⪢"),
    ("GreaterLess;", "≷"),
    ("GreaterSlantEqual;", "⩾"),
    ("GreaterTilde;", "≳"),
    ("Gscr;", "𝒢"),
    ("Gt;", "≫"),
    ("HARDcy;", "Ъ"),
    ("Hacek;", "ˇ"),
    ("Hat;", "^"),
    ("Hcirc;", "Ĥ"),
    ("Hfr;", "ℌ"),
    ("HilbertSpace;", "ℋ"),
    ("Hopf;", "ℍ"),
    ("HorizontalLine;", "─"),
    ("Hscr;", "ℋ"),
    ("Hstrok;", "Ħ"),
    ("HumpDownHump;", "≎"),
    ("HumpEqual;", "≏"),
    ("IEcy;", "Е"),
    ("IJlig;", "Ĳ"),
    ("IOcy;", "Ё"),
    ("Iacute", "Í"),
    ("Iacute;", "Í"),
    ("Icirc", "Î"),
    ("Icirc;", "Î"),
    ("Icy;", "И"),
    ("Idot;", "İ"),
    ("Ifr;", "ℑ"),
    ("Igrave", "Ì"),
    ("Igrave;", "Ì"),
    ("Im;", "ℑ"),
    ("Imacr;", "Ī"),
    ("ImaginaryI;", "ⅈ"),
    ("Implies;", "⇒"),
    ("Int;", "∬"),
    ("Integral;", "∫"),
    ("Intersection;", "⋂"),
    ("InvisibleComma;", "⁣"),
    ("InvisibleTimes;", "⁢"),
    ("Iogon;", "Į"),
    ("Iopf;", "𝕀"),
    ("Iota;", "Ι"),
    ("Iscr;", "ℐ"),
    ("Itilde;", "Ĩ"),
    ("Iukcy;", "І"),
    ("Iuml", "Ï"),
    ("Iuml;", "Ï"),
    ("Jcirc;", "Ĵ"),
    ("Jcy;", "Й"),
    ("Jfr;", "𝔍"),
    ("Jopf;", "𝕁"),
    ("Jscr;", "𝒥"),
    ("Jsercy;", "Ј"),
    ("Jukcy;", "Є"),
    ("KHcy;", "Х"),
    ("KJcy;", "Ќ"),
    ("Kappa;", "Κ"),
    ("Kcedil;", "Ķ"),
    ("Kcy;", "К"),
    ("Kfr;", "𝔎"),
    ("Kopf;", "𝕂"),
    ("Kscr;", "𝒦"),
    ("LJcy;", "Љ"),
    ("LT", "<"),
    ("LT;", "<"),
    ("Lacute;", "Ĺ"),
    ("Lambda;", "Λ"),
    ("Lang;", "⟪"),
    ("Laplacetrf;", "ℒ"),
    ("Larr;", "↞"),
    ("Lcaron;", "Ľ"),
    ("Lcedil;", "Ļ"),
    ("Lcy;", "Л"),
    ("LeftAngleBracket;", "⟨"),
    ("LeftArrow;", "←"),
    ("LeftArrowBar;", "⇤"),
    ("LeftArrowRightArrow;", "⇆"),
    ("LeftCeiling;", "⌈"),
    ("LeftDoubleBracket;", "⟦"),
    ("LeftDownTeeVector;", "⥡"),
    ("LeftDownVector;", "⇃"),
    ("LeftDownVectorBar;", "⥙"),
    ("LeftFloor;", "⌊"),
    ("LeftRightArrow;", "↔"),
    ("LeftRightVector;", "⥎"),
    ("LeftTee;", "⊣"),
    ("LeftTeeArrow;", "↤"),
    ("LeftTeeVector;", "⥚"),
    ("LeftTriangle;", "⊲"),
    ("LeftTriangleBar;", "⧏"),
    ("LeftTriangleEqual;", "⊴"),
    ("LeftUpDownVector;", "⥑"),
    ("LeftUpTeeVector;", "⥠"),
    ("LeftUpVector;", "↿"),
    ("LeftUpVectorBar;", "⥘"),
    ("LeftVector;", "↼"),
    ("LeftVectorBar;", "⥒"),
    ("Leftarrow;", "⇐"),
    ("Leftrightarrow;", "⇔"),
    ("LessEqualGreater;", "⋚"),
    ("LessFullEqual;", "≦"),
    ("LessGreater;", "≶"),
    ("LessLess;", "⪡"),
    ("LessSlantEqual;", "⩽"),
    ("LessTilde;", "≲"),
    ("Lfr;", "𝔏"),
    ("Ll;", "⋘"),
    ("Lleftarrow;", "⇚"),
    ("Lmidot;", "Ŀ"),
    ("LongLeftArrow;", "⟵"),
    ("LongLeftRightArrow;", "⟷"),
    ("LongRightArrow;", "⟶"),
    ("Longleftarrow;", "⟸"),
    ("Longleftrightarrow;", "⟺"),
    ("Longrightarrow;", "⟹"),
    ("Lopf;", "𝕃"),
    ("LowerLeftArrow;", "↙"),
    ("LowerRightArrow;", "↘"),
    ("Lscr;", "ℒ"),
    ("Lsh;", "↰"),
    ("Lstrok;", "Ł"),
    ("Lt;", "≪"),
    ("Map;", "⤅"),
    ("Mcy;", "М"),
    ("MediumSpace;", "\u{205F}"),
    ("Mellintrf;", "ℳ"),
    ("Mfr;", "𝔐"),
    ("MinusPlus;", "∓"),
    ("Mopf;", "𝕄"),
    ("Mscr;", "ℳ"),
    ("Mu;", "Μ"),
    ("NJcy;", "Њ"),
    ("Nacute;", "Ń"),
    ("Ncaron;", "Ň"),
    ("Ncedil;", "Ņ"),
    ("Ncy;", "Н"),
    ("NegativeMediumSpace;", "\u{200B}"),
    ("NegativeThickSpace;", "\u{200B}"),
    ("NegativeThinSpace;", "\u{200B}"),
    ("NegativeVeryThinSpace;", "\u{200B}"),
    ("NestedGreaterGreater;", "≫"),
    ("NestedLessLess;", "≪"),
    ("NewLine;", "\n"),
    ("Nfr;", "𝔑"),
    ("NoBreak;", "\u{2060}"),
    ("NonBreakingSpace;", "\u{A0}"),
    ("Nopf;", "ℕ"),
    ("Not;", "⫬"),
    ("NotCongruent;", "≢"),
    ("NotCupCap;", "≭"),
    ("NotDoubleVerticalBar;", "∦"),
    ("NotElement;", "∉"),
    ("NotEqual;", "≠"),
    ("NotEqualTilde;", "≂̸"),
    ("NotExists;", "∄"),
    ("NotGreater;", "≯"),
    ("NotGreaterEqual;", "≱"),
    ("NotGreaterFullEqual;", "≧̸"),
    ("NotGreaterGreater;", "≫̸"),
    ("NotGreaterLess;", "≹"),
    ("NotGreaterSlantEqual;", "⩾̸"),
    ("NotGreaterTilde;", "≵"),
    ("NotHumpDownHump;", "≎̸"),
    ("NotHumpEqual;", "≏̸"),
    ("NotLeftTriangle;", "⋪"),
    ("NotLeftTriangleBar;", "⧏̸"),
    ("NotLeftTriangleEqual;", "⋬"),
    ("NotLess;", "≮"),
    ("NotLessEqual;", "≰"),
    ("NotLessGreater;", "≸"),
    ("NotLessLess;", "≪̸"),
    ("NotLessSlantEqual;", "⩽̸"),
    ("NotLessTilde;", "≴"),
    ("NotNestedGreaterGreater;", "⪢̸"),
    ("NotNestedLessLess;", "⪡̸"),
    ("NotPrecedes;", "⊀"),
    ("NotPrecedesEqual;", "⪯̸"),
    ("NotPrecedesSlantEqual;", "⋠"),
    ("NotReverseElement;", "∌"),
    ("NotRightTriangle;", "⋫"),
    ("NotRightTriangleBar;", "⧐̸"),
    ("NotRightTriangleEqual;", "⋭"),
    ("NotSquareSubset;", "⊏̸"),
    ("NotSquareSubsetEqual;", "⋢"),
    ("NotSquareSuperset;", "⊐̸"),
    ("NotSquareSupersetEqual;", "⋣"),
    ("NotSubset;", "⊂⃒"),
    ("NotSubsetEqual;", "⊈"),
    ("NotSucceeds;", "⊁"),
    ("NotSucceedsEqual;", "⪰̸"),
    ("NotSucceedsSlantEqual;", "⋡"),
    ("NotSucceedsTilde;", "≿̸"),
    ("NotSuperset;", "⊃⃒"),
    ("NotSupersetEqual;", "⊉"),
    ("NotTilde;", "≁"),
    ("NotTildeEqual;", "≄"),
    ("NotTildeFullEqual;", "≇"),
    ("NotTildeTilde;", "≉"),
    ("NotVerticalBar;", "∤"),
    ("Nscr;", "𝒩"),
    ("Ntilde", "Ñ"),
    ("Ntilde;", "Ñ"),
    ("Nu;", "Ν"),
    ("OElig;", "Œ"),
    ("Oacute", "Ó"),
    ("Oacute;", "Ó"),
    ("Ocirc", "Ô"),
    ("Ocirc;", "Ô"),
    ("Ocy;", "О"),
    ("Odblac;", "Ő"),
    ("Ofr;", "𝔒"),
    ("Ograve", "Ò"),
    ("Ograve;", "Ò"),
    ("Omacr;", "Ō"),
    ("Omega;", "Ω"),
    ("Omicron;", "Ο"),
    ("Oopf;", "𝕆"),
    ("OpenCurlyDoubleQuote;", "“"),
    ("OpenCurlyQuote;", "‘"),
    ("Or;", "⩔"),
    ("Oscr;", "𝒪"),
    ("Oslash", "Ø"),
    ("Oslash;", "Ø"),
    ("Otilde", "Õ"),
    ("Otilde;", "Õ"),
    ("Otimes;", "⨷"),
    ("Ouml", "Ö"),
    ("Ouml;", "Ö"),
    ("OverBar;", "‾"),
    ("OverBrace;", "⏞"),
    ("OverBracket;", "⎴"),
    ("OverParenthesis;", "⏜"),
    ("PartialD;", "∂"),
    ("Pcy;", "П"),
    ("Pfr;", "𝔓"),
    ("Phi;", "Φ"),
    ("Pi;", "Π"),
    ("PlusMinus;", "±"),
    ("Poincareplane;", "ℌ"),
    ("Popf;", "ℙ"),
    ("Pr;", "⪻"),
    ("Precedes;", "≺"),
    ("PrecedesEqual;", "⪯"),
    ("PrecedesSlantEqual;", "≼"),
    ("PrecedesTilde;", "≾"),
    ("Prime;", "″"),
    ("Product;", "∏"),
    ("Proportion;", "∷"),
    ("Proportional;", "∝"),
    ("Pscr;", "𝒫"),
    ("Psi;", "Ψ"),
    ("QUOT", "\""),
    ("QUOT;", "\""),
    ("Qfr;", "𝔔"),
    ("Qopf;", "ℚ"),
    ("Qscr;", "𝒬"),
    ("RBarr;", "⤐"),
    ("REG", "®"),
    ("REG;", "®"),
    ("Racute;", "Ŕ"),
    ("Rang;", "⟫"),
    ("Rarr;", "↠"),
    ("Rarrtl;", "⤖"),
    ("Rcaron;", "Ř"),
    ("Rcedil;", "Ŗ"),
    ("Rcy;", "Р"),
    ("Re;", "ℜ"),
    ("ReverseElement;", "∋"),
    ("ReverseEquilibrium;", "⇋"),
    ("ReverseUpEquilibrium;", "⥯"),
    ("Rfr;", "ℜ"),
    ("Rho;", "Ρ"),
    ("RightAngleBracket;", "⟩"),
    ("RightArrow;", "→"),
    ("RightArrowBar;", "⇥"),
    ("RightArrowLeftArrow;", "⇄"),
    ("RightCeiling;", "⌉"),
    ("RightDoubleBracket;", "⟧"),
    ("RightDownTeeVector;", "⥝"),
    ("RightDownVector;", "⇂"),
    ("RightDownVectorBar;", "⥕"),
    ("RightFloor;", "⌋"),
    ("RightTee;", "⊢"),
    ("RightTeeArrow;", "↦"),
    ("RightTeeVector;", "⥛"),
    ("RightTriangle;", "⊳"),
    ("RightTriangleBar;", "⧐"),
    ("RightTriangleEqual;", "⊵"),
    ("RightUpDownVector;", "⥏"),
    ("RightUpTeeVector;", "⥜"),
    ("RightUpVector;", "↾"),
    ("RightUpVectorBar;", "⥔"),
    ("RightVector;", "⇀"),
    ("RightVectorBar;", "⥓"),
    ("Rightarrow;", "⇒"),
    ("Ropf;", "ℝ"),
    ("RoundImplies;", "⥰"),
    ("Rrightarrow;", "⇛"),
    ("Rscr;", "ℛ"),
    ("Rsh;", "↱"),
    ("RuleDelayed;", "⧴"),
    ("SHCHcy;", "Щ"),
    ("SHcy;", "Ш"),
    ("SOFTcy;", "Ь"),
    ("Sacute;", "Ś"),
    ("Sc;", "⪼"),
    ("Scaron;", "Š"),
    ("Scedil;", "Ş"),
    ("Scirc;", "Ŝ"),
    ("Scy;", "С"),
    ("Sfr;", "𝔖"),
    ("ShortDownArrow;", "↓"),
    ("ShortLeftArrow;", "←"),
    ("ShortRightArrow;", "→"),
    ("ShortUpArrow;", "↑"),
    ("Sigma;", "Σ"),
    ("SmallCircle;", "∘"),
    ("Sopf;", "𝕊"),
    ("Sqrt;", "√"),
    ("Square;", "□"),
    ("SquareIntersection;", "⊓"),
    ("SquareSubset;", "⊏"),
    ("SquareSubsetEqual;", "⊑"),
    ("SquareSuperset;", "⊐"),
    ("SquareSupersetEqual;", "⊒"),
    ("SquareUnion;", "⊔"),
    ("Sscr;", "𝒮"),
    ("Star;", "⋆"),
    ("Sub;", "⋐"),
    ("Subset;", "⋐"),
    ("SubsetEqual;", "⊆"),
    ("Succeeds;", "≻"),
    ("SucceedsEqual;", "⪰"),
    ("SucceedsSlantEqual;", "≽"),
    ("SucceedsTilde;", "≿"),
    ("SuchThat;", "∋"),
    ("Sum;", "∑"),
    ("Sup;", "⋑"),
    ("Superset;", "⊃"),
    ("SupersetEqual;", "⊇"),
    ("Supset;", "⋑"),
    ("THORN", "Þ"),
    ("THORN;", "Þ"),
    ("TRADE;", "™"),
    ("TSHcy;", "Ћ"),
    ("TScy;", "Ц"),
    ("Tab;", "\t"),
    ("Tau;", "Τ"),
    ("Tcaron;", "Ť"),
    ("Tcedil;", "Ţ"),
    ("Tcy;", "Т"),
    ("Tfr;", "𝔗"),
    ("Therefore;", "∴"),
    ("Theta;", "Θ"),
    ("ThickSpace;", "\u{205F}\u{200A}"),
    ("ThinSpace;", "\u{2009}"),
    ("Tilde;", "∼"),
    ("TildeEqual;", "≃"),
    ("TildeFullEqual;", "≅"),
    ("TildeTilde;", "≈"),
    ("Topf;", "𝕋"),
    ("TripleDot;", "⃛"),
    ("Tscr;", "𝒯"),
    ("Tstrok;", "Ŧ"),
    ("Uacute", "Ú"),
    ("Uacute;", "Ú"),
    ("Uarr;", "↟"),
    ("Uarrocir;", "⥉"),
    ("Ubrcy;", "Ў"),
    ("Ubreve;", "Ŭ"),
    ("Ucirc", "Û"),
    ("Ucirc;", "Û"),
    ("Ucy;", "У"),
    ("Udblac;", "Ű"),
    ("Ufr;", "𝔘"),
    ("Ugrave", "Ù"),
    ("Ugrave;", "Ù"),
    ("Umacr;", "Ū"),
    ("UnderBar;", "_"),
    ("UnderBrace;", "⏟"),
    ("UnderBracket;", "⎵"),
    ("UnderParenthesis;", "⏝"),
    ("Union;", "⋃"),
    ("UnionPlus;", "⊎"),
    ("Uogon;", "Ų"),
    ("Uopf;", "𝕌"),
    ("UpArrow;", "↑"),
    ("UpArrowBar;", "⤒"),
    ("UpArrowDownArrow;", "⇅"),
    ("UpDownArrow;", "↕"),
    ("UpEquilibrium;", "⥮"),
    ("UpTee;", "⊥"),
    ("UpTeeArrow;", "↥"),
    ("Uparrow;", "⇑"),
    ("Updownarrow;", "⇕"),
    ("UpperLeftArrow;", "↖"),
    ("UpperRightArrow;", "↗"),
    ("Upsi;", "ϒ"),
    ("Upsilon;", "Υ"),
    ("Uring;", "Ů"),
    ("Uscr;", "𝒰"),
    ("Utilde;", "Ũ"),
    ("Uuml", "Ü"),
    ("Uuml;", "Ü"),
    ("VDash;", "⊫"),
    ("Vbar;", "⫫"),
    ("Vcy;", "В"),
    ("Vdash;", "⊩"),
    ("Vdashl;", "⫦"),
    ("Vee;", "⋁"),
    ("Verbar;", "‖"),
    ("Vert;", "‖"),
    ("VerticalBar;", "∣"),
    ("VerticalLine;", "|"),
    ("VerticalSeparator;", "❘"),
    ("VerticalTilde;", "≀"),
    ("VeryThinSpace;", "\u{200A}"),
    ("Vfr;", "𝔙"),
    ("Vopf;", "𝕍"),
    ("Vscr;", "𝒱"),
    ("Vvdash;", "⊪"),
    ("Wcirc;", "Ŵ"),
    ("Wedge;", "⋀"),
    ("Wfr;", "𝔚"),
    ("Wopf;", "𝕎"),
    ("Wscr;", "𝒲"),
    ("Xfr;", "𝔛"),
    ("Xi;", "Ξ"),
    ("Xopf;", "𝕏"),
    ("Xscr;", "𝒳"),
    ("YAcy;", "Я"),
    ("YIcy;", "Ї"),
    ("YUcy;", "Ю"),
    ("Yacute", "Ý"),
    ("Yacute;", "Ý"),
    ("Ycirc;", "Ŷ"),
    ("Ycy;", "Ы"),
    ("Yfr;", "𝔜"),
    ("Yopf;", "𝕐"),
    ("Yscr;", "𝒴"),
    ("Yuml;", "Ÿ"),
    ("ZHcy;", "Ж"),
    ("Zacute;", "Ź"),
    ("Zcaron;", "Ž"),
    ("Zcy;", "З"),
    ("Zdot;", "Ż"),
    ("ZeroWidthSpace;", "\u{200B}"),
    ("Zeta;", "Ζ"),
    ("Zfr;", "ℨ"),
    ("Zopf;", "ℤ"),
    ("Zscr;", "𝒵"),
    ("aacute", "á"),
    ("aacute;", "á"),
    ("abreve;", "ă"),
    ("ac;", "∾"),
    ("acE;", "∾̳"),
    ("acd;", "∿"),
    ("acirc", "â"),
    ("acirc;", "â"),
    ("acute", "´"),
    ("acute;", "´"),
    ("acy;", "а"),
    ("aelig", "æ"),
    ("aelig;", "æ"),
    ("af;", "⁡"),
    ("afr;", "𝔞"),
    ("agrave", "à"),
    ("agrave;", "à"),
    ("alefsym;", "ℵ"),
    ("aleph;", "ℵ"),
    ("alpha;", "α"),
    ("amacr;", "ā"),
    ("amalg;", "⨿"),
    ("amp", "&"),
    ("amp;", "&"),
    ("and;", "∧"),
    ("andand;", "⩕"),
    ("andd;", "⩜"),
    ("andslope;", "⩘"),
    ("andv;", "⩚"),
    ("ang;", "∠"),
    ("ange;", "⦤"),
    ("angle;", "∠"),
    ("angmsd;", "∡"),
    ("angmsdaa;", "⦨"),
    ("angmsdab;", "⦩"),
    ("angmsdac;", "⦪"),
    ("angmsdad;", "⦫"),
    ("angmsdae;", "⦬"),
    ("angmsdaf;", "⦭"),
    ("angmsdag;", "⦮"),
    ("angmsdah;", "⦯"),
    ("angrt;", "∟"),
    ("angrtvb;", "⊾"),
    ("angrtvbd;", "⦝"),
    ("angsph;", "∢"),
    ("angst;", "Å"),
    ("angzarr;", "⍼"),
    ("aogon;", "ą"),
    ("aopf;", "𝕒"),
    ("ap;", "≈"),
    ("apE;", "⩰"),
    ("apacir;", "⩯"),
    ("ape;", "≊"),
    ("apid;", "≋"),
    ("apos;", "'"),
    ("approx;", "≈"),
    ("approxeq;", "≊"),
    ("aring", "å"),
    ("aring;", "å"),
    ("ascr;", "𝒶"),
    ("ast;", "*"),
    ("asymp;", "≈"),
    ("asympeq;", "≍"),
    ("atilde", "ã"),
    ("atilde;", "ã"),
    ("auml", "ä"),
    ("auml;", "ä"),
    ("awconint;", "∳"),
    ("awint;", "⨑"),
    ("bNot;", "⫭"),
    ("backcong;", "≌"),
    ("backepsilon;", "϶"),
    ("backprime;", "‵"),
    ("backsim;", "∽"),
    ("backsimeq;", "⋍"),
    ("barvee;", "⊽"),
    ("barwed;", "⌅"),
    ("barwedge;", "⌅"),
    ("bbrk;", "⎵"),
    ("bbrktbrk;", "⎶"),
    ("bcong;", "≌"),
    ("bcy;", "б"),
    ("bdquo;", "„"),
    ("becaus;", "∵"),
    ("because;", "∵"),
    ("bemptyv;", "⦰"),
    ("bepsi;", "϶"),
    ("bernou;", "ℬ"),
    ("beta;", "β"),
    ("beth;", "ℶ"),
    ("between;", "≬"),
    ("bfr;", "𝔟"),
    ("bigcap;", "⋂"),
    ("bigcirc;", "◯"),
    ("bigcup;", "⋃"),
    ("bigodot;", "⨀"),
    ("bigoplus;", "⨁"),
    ("bigotimes;", "⨂"),
    ("bigsqcup;", "⨆"),
    ("bigstar;", "★"),
    ("bigtriangledown;", "▽"),
    ("bigtriangleup;", "△"),
    ("biguplus;", "⨄"),
    ("bigvee;", "⋁"),
    ("bigwedge;", "⋀"),
    ("bkarow;", "⤍"),
    ("blacklozenge;", "⧫"),
    ("blacksquare;", "▪"),
    ("blacktriangle;", "▴"),
    ("blacktriangledown;", "▾"),
    ("blacktriangleleft;", "◂"),
    ("blacktriangleright;", "▸"),
    ("blank;", "␣"),
    ("blk12;", "▒"),
    ("blk14;", "░"),
    ("blk34;", "▓"),
    ("block;", "█"),
    ("bne;", "=⃥"),
    ("bnequiv;", "≡⃥"),
    ("bnot;", "⌐"),
    ("bopf;", "𝕓"),
    ("bot;", "⊥"),
    ("bottom;", "⊥"),
    ("bowtie;", "⋈"),
    ("boxDL;", "╗"),
    ("boxDR;", "╔"),
    ("boxDl;", "╖"),
    ("boxDr;", "╓"),
    ("boxH;", "═"),
    ("boxHD;", "╦"),
    ("boxHU;", "╩"),
    ("boxHd;", "╤"),
    ("boxHu;", "╧"),
    ("boxUL;", "╝"),
    ("boxUR;", "╚"),
    ("boxUl;", "╜"),
    ("boxUr;", "╙"),
    ("boxV;", "║"),
    ("boxVH;", "╬"),
    ("boxVL;", "╣"),
    ("boxVR;", "╠"),
    ("boxVh;", "╫"),
    ("boxVl;", "╢"),
    ("boxVr;", "╟"),
    ("boxbox;", "⧉"),
    ("boxdL;", "╕"),
    ("boxdR;", "╒"),
    ("boxdl;", "┐"),
    ("boxdr;", "┌"),
    ("boxh;", "─"),
    ("boxhD;", "╥"),
    ("boxhU;", "╨"),
    ("boxhd;", "┬"),
    ("boxhu;", "┴"),
    ("boxminus;", "⊟"),
    ("boxplus;", "⊞"),
    ("boxtimes;", "⊠"),
    ("boxuL;", "╛"),
    ("boxuR;", "╘"),
    ("boxul;", "┘"),
    ("boxur;", "└"),
    ("boxv;", "│"),
    ("boxvH;", "╪"),
    ("boxvL;", "╡"),
    ("boxvR;", "╞"),
    ("boxvh;", "┼"),
    ("boxvl;", "┤"),
    ("boxvr;", "├"),
    ("bprime;", "‵"),
    ("breve;", "˘"),
    ("brvbar", "¦"),
    ("brvbar;", "¦"),
    ("bscr;", "𝒷"),
    ("bsemi;", "⁏"),
    ("bsim;", "∽"),
    ("bsime;", "⋍"),
    ("bsol;", "\\"),
    ("bsolb;", "⧅"),
    ("bsolhsub;", "⟈"),
    ("bull;", "•"),
    ("bullet;", "•"),
    ("bump;", "≎"),
    ("bumpE;", "⪮"),
    ("bumpe;", "≏"),
    ("bumpeq;", "≏"),
    ("cacute;", "ć"),
    ("cap;", "∩"),
    ("capand;", "⩄"),
    ("capbrcup;", "⩉"),
    ("capcap;", "⩋"),
    ("capcup;", "⩇"),
    ("capdot;", "⩀"),
    ("caps;", "∩︀"),
    ("caret;", "⁁"),
    ("caron;", "ˇ"),
    ("ccaps;", "⩍"),
    ("ccaron;", "č"),
    ("ccedil", "ç"),
    ("ccedil;", "ç"),
    ("ccirc;", "ĉ"),
    ("ccups;", "⩌"),
    ("ccupssm;", "⩐"),
    ("cdot;", "ċ"),
    ("cedil", "¸"),
    ("cedil;", "¸"),
    ("cemptyv;", "⦲"),
    ("cent", "¢"),
    ("cent;", "¢"),
    ("centerdot;", "·"),
    ("cfr;", "𝔠"),
    ("chcy;", "ч"),
    ("check;", "✓"),
    ("checkmark;", "✓"),
    ("chi;", "χ"),
    ("cir;", "○"),
    ("cirE;", "⧃"),
    ("circ;", "ˆ"),
    ("circeq;", "≗"),
    ("circlearrowleft;", "↺"),
    ("circlearrowright;", "↻"),
    ("circledR;", "®"),
    ("circledS;", "Ⓢ"),
    ("circledast;", "⊛"),
    ("circledcirc;", "⊚"),
    ("circleddash;", "⊝"),
    ("cire;", "≗"),
    ("cirfnint;", "⨐"),
    ("cirmid;", "⫯"),
    ("cirscir;", "⧂"),
    ("clubs;", "♣"),
    ("clubsuit;", "♣"),
    ("colon;", ":"),
    ("colone;", "≔"),
    ("coloneq;", "≔"),
    ("comma;", ","),
    ("commat;", "@"),
    ("comp;", "∁"),
    ("compfn;", "∘"),
    ("complement;", "∁"),
    ("complexes;", "ℂ"),
    ("cong;", "≅"),
    ("congdot;", "⩭"),
    ("conint;", "∮"),
    ("copf;", "𝕔"),
    ("coprod;", "∐"),
    ("copy", "©"),
    ("copy;", "©"),
    ("copysr;", "℗"),
    ("crarr;", "↵"),
    ("cross;", "✗"),
    ("cscr;", "𝒸"),
    ("csub;", "⫏"),
    ("csube;", "⫑"),
    ("csup;", "⫐"),
    ("csupe;", "⫒"),
    ("ctdot;", "⋯"),
    ("cudarrl;", "⤸"),
    ("cudarrr;", "⤵"),
    ("cuepr;", "⋞"),
    ("cuesc;", "⋟"),
    ("cularr;", "↶"),
    ("cularrp;", "⤽"),
    ("cup;", "∪"),
    ("cupbrcap;", "⩈"),
    ("cupcap;", "⩆"),
    ("cupcup;", "⩊"),
    ("cupdot;", "⊍"),
    ("cupor;", "⩅"),
    ("cups;", "∪︀"),
    ("curarr;", "↷"),
    ("curarrm;", "⤼"),
    ("curlyeqprec;", "⋞"),
    ("curlyeqsucc;", "⋟"),
    ("curlyvee;", "⋎"),
    ("curlywedge;", "⋏"),
    ("curren", "¤"),
    ("curren;", "¤"),
    ("curvearrowleft;", "↶"),
    ("curvearrowright;", "↷"),
    ("cuvee;", "⋎"),
    ("cuwed;", "⋏"),
    ("cwconint;", "∲"),
    ("cwint;", "∱"),
    ("cylcty;", "⌭"),
    ("dArr;", "⇓"),
    ("dHar;", "⥥"),
    ("dagger;", "†"),
    ("daleth;", "ℸ"),
    ("darr;", "↓"),
    ("dash;", "‐"),
    ("dashv;", "⊣"),
    ("dbkarow;", "⤏"),
    ("dblac;", "˝"),
    ("dcaron;", "ď"),
    ("dcy;", "д"),
    ("dd;", "ⅆ"),
    ("ddagger;", "‡"),
    ("ddarr;", "⇊"),
    ("ddotseq;", "⩷"),
    ("deg", "°"),
    ("deg;", "°"),
    ("delta;", "δ"),
    ("demptyv;", "⦱"),
    ("dfisht;", "⥿"),
    ("dfr;", "𝔡"),
    ("dharl;", "⇃"),
    ("dharr;", "⇂"),
    ("diam;", "⋄"),
    ("diamond;", "⋄"),
    ("diamondsuit;", "♦"),
    ("diams;", "♦"),
    ("die;", "¨"),
    ("digamma;", "ϝ"),
    ("disin;", "⋲"),
    ("div;", "÷"),
    ("divide", "÷"),
    ("divide;", "÷"),
    ("divideontimes;", "⋇"),
    ("divonx;", "⋇"),
    ("djcy;", "ђ"),
    ("dlcorn;", "⌞"),
    ("dlcrop;", "⌍"),
    ("dollar;", "$"),
    ("dopf;", "𝕕"),
    ("dot;", "˙"),
    ("doteq;", "≐"),
    ("doteqdot;", "≑"),
    ("dotminus;", "∸"),
    ("dotplus;", "∔"),
    ("dotsquare;", "⊡"),
    ("doublebarwedge;", "⌆"),
    ("downarrow;", "↓"),
    ("downdownarrows;", "⇊"),
    ("downharpoonleft;", "⇃"),
    ("downharpoonright;", "⇂"),
    ("drbkarow;", "⤐"),
    ("drcorn;", "⌟"),
    ("drcrop;", "⌌"),
    ("dscr;", "𝒹"),
    ("dscy;", "ѕ"),
    ("dsol;", "⧶"),
    ("dstrok;", "đ"),
    ("dtdot;", "⋱"),
    ("dtri;", "▿"),
    ("dtrif;", "▾"),
    ("duarr;", "⇵"),
    ("duhar;", "⥯"),
    ("dwangle;", "⦦"),
    ("dzcy;", "џ"),
    ("dzigrarr;", "⟿"),
    ("eDDot;", "⩷"),
    ("eDot;", "≑"),
    ("eacute", "é"),
    ("eacute;", "é"),
    ("easter;", "⩮"),
    ("ecaron;", "ě"),
    ("ecir;", "≖"),
    ("ecirc", "ê"),
    ("ecirc;", "ê"),
    ("ecolon;", "≕"),
    ("ecy;", "э"),
    ("edot;", "ė"),
    ("ee;", "ⅇ"),
    ("efDot;", "≒"),
    ("efr;", "𝔢"),
    ("eg;", "⪚"),
    ("egrave", "è"),
    ("egrave;", "è"),
    ("egs;", "⪖"),
    ("egsdot;", "⪘"),
    ("el;", "⪙"),
    ("elinters;", "⏧"),
    ("ell;", "ℓ"),
    ("els;", "⪕"),
    ("elsdot;", "⪗"),
    ("emacr;", "ē"),
    ("empty;", "∅"),
    ("emptyset;", "∅"),
    ("emptyv;", "∅"),
    ("emsp13;", "\u{2004}"),
    ("emsp14;", "\u{2005}"),
    ("emsp;", "\u{2003}"),
    ("eng;", "ŋ"),
    ("ensp;", "\u{2002}"),
    ("eogon;", "ę"),
    ("eopf;", "𝕖"),
    ("epar;", "⋕"),
    ("eparsl;", "⧣"),
    ("eplus;", "⩱"),
    ("epsi;", "ε"),
    ("epsilon;", "ε"),
    ("epsiv;", "ϵ"),
    ("eqcirc;", "≖"),
    ("eqcolon;", "≕"),
    ("eqsim;", "≂"),
    ("eqslantgtr;", "⪖"),
    ("eqslantless;", "⪕"),
    ("equals;", "="),
    ("equest;", "≟"),
    ("equiv;", "≡"),
    ("equivDD;", "⩸"),
    ("eqvparsl;", "⧥"),
    ("erDot;", "≓"),
    ("erarr;", "⥱"),
    ("escr;", "ℯ"),
    ("esdot;", "≐"),
    ("esim;", "≂"),
    ("eta;", "η"),
    ("eth", "ð"),
    ("eth;", "ð"),
    ("euml", "ë"),
    ("euml;", "ë"),
    ("euro;", "€"),
    ("excl;", "!"),
    ("exist;", "∃"),
    ("expectation;", "ℰ"),
    ("exponentiale;", "ⅇ"),
    ("fallingdotseq;", "≒"),
    ("fcy;", "ф"),
    ("female;", "♀"),
    ("ffilig;", "ﬃ"),
    ("fflig;", "ﬀ"),
    ("ffllig;", "ﬄ"),
    ("ffr;", "𝔣"),
    ("filig;", "ﬁ"),
    ("fjlig;", "fj"),
    ("flat;", "♭"),
    ("fllig;", "ﬂ"),
    ("fltns;", "▱"),
    ("fnof;", "ƒ"),
    ("fopf;", "𝕗"),
    ("forall;", "∀"),
    ("fork;", "⋔"),
    ("forkv;", "⫙"),
    ("fpartint;", "⨍"),
    ("frac12", "½"),
    ("frac12;", "½"),
    ("frac13;", "⅓"),
    ("frac14", "¼"),
    ("frac14;", "¼"),
    ("frac15;", "⅕"),
    ("frac16;", "⅙"),
    ("frac18;", "⅛"),
    ("frac23;", "⅔"),
    ("frac25;", "⅖"),
    ("frac34", "¾"),
    ("frac34;", "¾"),
    ("frac35;", "⅗"),
    ("frac38;", "⅜"),
    ("frac45;", "⅘"),
    ("frac56;", "⅚"),
    ("frac58;", "⅝"),
    ("frac78;", "⅞"),
    ("frasl;", "⁄"),
    ("frown;", "⌢"),
    ("fscr;", "𝒻"),
    ("gE;", "≧"),
    ("gEl;", "⪌"),
    ("gacute;", "ǵ"),
    ("gamma;", "γ"),
    ("gammad;", "ϝ"),
    ("gap;", "⪆"),
    ("gbreve;", "ğ"),
    ("gcirc;", "ĝ"),
    ("gcy;", "г"),
    ("gdot;", "ġ"),
    ("ge;", "≥"),
    ("gel;", "⋛"),
    ("geq;", "≥"),
    ("geqq;", "≧"),
    ("geqslant;", "⩾"),
    ("ges;", "⩾"),
    ("gescc;", "⪩"),
    ("gesdot;", "⪀"),
    ("gesdoto;", "⪂"),
    ("gesdotol;", "⪄"),
    ("gesl;", "⋛︀"),
    ("gesles;", "⪔"),
    ("gfr;", "𝔤"),
    ("gg;", "≫"),
    ("ggg;", "⋙"),
    ("gimel;", "ℷ"),
    ("gjcy;", "ѓ"),
    ("gl;", "≷"),
    ("glE;", "⪒"),
    ("gla;", "⪥"),
    ("glj;", "⪤"),
    ("gnE;", "≩"),
    ("gnap;", "⪊"),
    ("gnapprox;", "⪊"),
    ("gne;", "⪈"),
    ("gneq;", "⪈"),
    ("gneqq;", "≩"),
    ("gnsim;", "⋧"),
    ("gopf;", "𝕘"),
    ("grave;", "`"),
    ("gscr;", "ℊ"),
    ("gsim;", "≳"),
    ("gsime;", "⪎"),
    ("gsiml;", "⪐"),
    ("gt", ">"),
    ("gt;", ">"),
    ("gtcc;", "⪧"),
    ("gtcir;", "⩺"),
    ("gtdot;", "⋗"),
    ("gtlPar;", "⦕"),
    ("gtquest;", "⩼"),
    ("gtrapprox;", "⪆"),
    ("gtrarr;", "⥸"),
    ("gtrdot;", "⋗"),
    ("gtreqless;", "⋛"),
    ("gtreqqless;", "⪌"),
    ("gtrless;", "≷"),
    ("gtrsim;", "≳"),
    ("gvertneqq;", "≩︀"),
    ("gvnE;", "≩︀"),
    ("hArr;", "⇔"),
    ("hairsp;", "\u{200A}"),
    ("half;", "½"),
    ("hamilt;", "ℋ"),
    ("hardcy;", "ъ"),
    ("harr;", "↔"),
    ("harrcir;", "⥈"),
    ("harrw;", "↭"),
    ("hbar;", "ℏ"),
    ("hcirc;", "ĥ"),
    ("hearts;", "♥"),
    ("heartsuit;", "♥"),
    ("hellip;", "…"),
    ("hercon;", "⊹"),
    ("hfr;", "𝔥"),
    ("hksearow;", "⤥"),
    ("hkswarow;", "⤦"),
    ("hoarr;", "⇿"),
    ("homtht;", "∻"),
    ("hookleftarrow;", "↩"),
    ("hookrightarrow;", "↪"),
    ("hopf;", "𝕙"),
    ("horbar;", "―"),
    ("hscr;", "𝒽"),
    ("hslash;", "ℏ"),
    ("hstrok;", "ħ"),
    ("hybull;", "⁃"),
    ("hyphen;", "‐"),
    ("iacute", "í"),
    ("iacute;", "í"),
    ("ic;", "⁣"),
    ("icirc", "î"),
    ("icirc;", "î"),
    ("icy;", "и"),
    ("iecy;", "е"),
    ("iexcl", "¡"),
    ("iexcl;", "¡"),
    ("iff;", "⇔"),
    ("ifr;", "𝔦"),
    ("igrave", "ì"),
    ("igrave;", "ì"),
    ("ii;", "ⅈ"),
    ("iiiint;", "⨌"),
    ("iiint;", "∭"),
    ("iinfin;", "⧜"),
    ("iiota;", "℩"),
    ("ijlig;", "ĳ"),
    ("imacr;", "ī"),
    ("image;", "ℑ"),
    ("imagline;", "ℐ"),
    ("imagpart;", "ℑ"),
    ("imath;", "ı"),
    ("imof;", "⊷"),
    ("imped;", "Ƶ"),
    ("in;", "∈"),
    ("incare;", "℅"),
    ("infin;", "∞"),
    ("infintie;", "⧝"),
    ("inodot;", "ı"),
    ("int;", "∫"),
    ("intcal;", "⊺"),
    ("integers;", "ℤ"),
    ("intercal;", "⊺"),
    ("intlarhk;", "⨗"),
    ("intprod;", "⨼"),
    ("iocy;", "ё"),
    ("iogon;", "į"),
    ("iopf;", "𝕚"),
    ("iota;", "ι"),
    ("iprod;", "⨼"),
    ("iquest", "¿"),
    ("iquest;", "¿"),
    ("iscr;", "𝒾"),
    ("isin;", "∈"),
    ("isinE;", "⋹"),
    ("isindot;", "⋵"),
    ("isins;", "⋴"),
    ("isinsv;", "⋳"),
    ("isinv;", "∈"),
    ("it;", "⁢"),
    ("itilde;", "ĩ"),
    ("iukcy;", "і"),
    ("iuml", "ï"),
    ("iuml;", "ï"),
    ("jcirc;", "ĵ"),
    ("jcy;", "й"),
    ("jfr;", "𝔧"),
    ("jmath;", "ȷ"),
    ("jopf;", "𝕛"),
    ("jscr;", "𝒿"),
    ("jsercy;", "ј"),
    ("jukcy;", "є"),
    ("kappa;", "κ"),
    ("kappav;", "ϰ"),
    ("kcedil;", "ķ"),
    ("kcy;", "к"),
    ("kfr;", "𝔨"),
    ("kgreen;", "ĸ"),
    ("khcy;", "х"),
    ("kjcy;", "ќ"),
    ("kopf;", "𝕜"),
    ("kscr;", "𝓀"),
    ("lAarr;", "⇚"),
    ("lArr;", "⇐"),
    ("lAtail;", "⤛"),
    ("lBarr;", "⤎"),
    ("lE;", "≦"),
    ("lEg;", "⪋"),
    ("lHar;", "⥢"),
    ("lacute;", "ĺ"),
    ("laemptyv;", "⦴"),
    ("lagran;", "ℒ"),
    ("lambda;", "λ"),
    ("lang;", "⟨"),
    ("langd;", "⦑"),
    ("langle;", "⟨"),
    ("lap;", "⪅"),
    ("laquo", "«"),
    ("laquo;", "«"),
    ("larr;", "←"),
    ("larrb;", "⇤"),
    ("larrbfs;", "⤟"),
    ("larrfs;", "⤝"),
    ("larrhk;", "↩"),
    ("larrlp;", "↫"),
    ("larrpl;", "⤹"),
    ("larrsim;", "⥳"),
    ("larrtl;", "↢"),
    ("lat;", "⪫"),
    ("latail;", "⤙"),
    ("late;", "⪭"),
    ("lates;", "⪭︀"),
    ("lbarr;", "⤌"),
    ("lbbrk;", "❲"),
    ("lbrace;", "{"),
    ("lbrack;", "["),
    ("lbrke;", "⦋"),
    ("lbrksld;", "⦏"),
    ("lbrkslu;", "⦍"),
    ("lcaron;", "ľ"),
    ("lcedil;", "ļ"),
    ("lceil;", "⌈"),
    ("lcub;", "{"),
    ("lcy;", "л"),
    ("ldca;", "⤶"),
    ("ldquo;", "“"),
    ("ldquor;", "„"),
    ("ldrdhar;", "⥧"),
    ("ldrushar;", "⥋"),
    ("ldsh;", "↲"),
    ("le;", "≤"),
    ("leftarrow;", "←"),
    ("leftarrowtail;", "↢"),
    ("leftharpoondown;", "↽"),
    ("leftharpoonup;", "↼"),
    ("leftleftarrows;", "⇇"),
    ("leftrightarrow;", "↔"),
    ("leftrightarrows;", "⇆"),
    ("leftrightharpoons;", "⇋"),
    ("leftrightsquigarrow;", "↭"),
    ("leftthreetimes;", "⋋"),
    ("leg;", "⋚"),
    ("leq;", "≤"),
    ("leqq;", "≦"),
    ("leqslant;", "⩽"),
    ("les;", "⩽"),
    ("lescc;", "⪨"),
    ("lesdot;", "⩿"),
    ("lesdoto;", "⪁"),
    ("lesdotor;", "⪃"),
    ("lesg;", "⋚︀"),
    ("lesges;", "⪓"),
    ("lessapprox;", "⪅"),
    ("lessdot;", "⋖"),
    ("lesseqgtr;", "⋚"),
    ("lesseqqgtr;", "⪋"),
    ("lessgtr;", "≶"),
    ("lesssim;", "≲"),
    ("lfisht;", "⥼"),
    ("lfloor;", "⌊"),
    ("lfr;", "𝔩"),
    ("lg;", "≶"),
    ("lgE;", "⪑"),
    ("lhard;", "↽"),
    ("lharu;", "↼"),
    ("lharul;", "⥪"),
    ("lhblk;", "▄"),
    ("ljcy;", "љ"),
    ("ll;", "≪"),
    ("llarr;", "⇇"),
    ("llcorner;", "⌞"),
    ("llhard;", "⥫"),
    ("lltri;", "◺"),
    ("lmidot;", "ŀ"),
    ("lmoust;", "⎰"),
    ("lmoustache;", "⎰"),
    ("lnE;", "≨"),
    ("lnap;", "⪉"),
    ("lnapprox;", "⪉"),
    ("lne;", "⪇"),
    ("lneq;", "⪇"),
    ("lneqq;", "≨"),
    ("lnsim;", "⋦"),
    ("loang;", "⟬"),
    ("loarr;", "⇽"),
    ("lobrk;", "⟦"),
    ("longleftarrow;", "⟵"),
    ("longleftrightarrow;", "⟷"),
    ("longmapsto;", "⟼"),
    ("longrightarrow;", "⟶"),
    ("looparrowleft;", "↫"),
    ("looparrowright;", "↬"),
    ("lopar;", "⦅"),
    ("lopf;", "𝕝"),
    ("loplus;", "⨭"),
    ("lotimes;", "⨴"),
    ("lowast;", "∗"),
    ("lowbar;", "_"),
    ("loz;", "◊"),
    ("lozenge;", "◊"),
    ("lozf;", "⧫"),
    ("lpar;", "("),
    ("lparlt;", "⦓"),
    ("lrarr;", "⇆"),
    ("lrcorner;", "⌟"),
    ("lrhar;", "⇋"),
    ("lrhard;", "⥭"),
    ("lrm;", "‎"),
    ("lrtri;", "⊿"),
    ("lsaquo;", "‹"),
    ("lscr;", "𝓁"),
    ("lsh;", "↰"),
    ("lsim;", "≲"),
    ("lsime;", "⪍"),
    ("lsimg;", "⪏"),
    ("lsqb;", "["),
    ("lsquo;", "‘"),
    ("lsquor;", "‚"),
    ("lstrok;", "ł"),
    ("lt", "<"),
    ("lt;", "<"),
    ("ltcc;", "⪦"),
    ("ltcir;", "⩹"),
    ("ltdot;", "⋖"),
    ("lthree;", "⋋"),
    ("ltimes;", "⋉"),
    ("ltlarr;", "⥶"),
    ("ltquest;", "⩻"),
    ("ltrPar;", "⦖"),
    ("ltri;", "◃"),
    ("ltrie;", "⊴"),
    ("ltrif;", "◂"),
    ("lurdshar;", "⥊"),
    ("luruhar;", "⥦"),
    ("lvertneqq;", "≨︀"),
    ("lvnE;", "≨︀"),
    ("mDDot;", "∺"),
    ("macr", "¯"),
    ("macr;", "¯"),
    ("male;", "♂"),
    ("malt;", "✠"),
    ("maltese;", "✠"),
    ("map;", "↦"),
    ("mapsto;", "↦"),
    ("mapstodown;", "↧"),
    ("mapstoleft;", "↤"),
    ("mapstoup;", "↥"),
    ("marker;", "▮"),
    ("mcomma;", "⨩"),
    ("mcy;", "м"),
    ("mdash;", "—"),
    ("measuredangle;", "∡"),
    ("mfr;", "𝔪"),
    ("mho;", "℧"),
    ("micro", "µ"),
    ("micro;", "µ"),
    ("mid;", "∣"),
    ("midast;", "*"),
    ("midcir;", "⫰"),
    ("middot", "·"),
    ("middot;", "·"),
    ("minus;", "−"),
    ("minusb;", "⊟"),
    ("minusd;", "∸"),
    ("minusdu;", "⨪"),
    ("mlcp;", "⫛"),
    ("mldr;", "…"),
    ("mnplus;", "∓"),
    ("models;", "⊧"),
    ("mopf;", "𝕞"),
    ("mp;", "∓"),
    ("mscr;", "𝓂"),
    ("mstpos;", "∾"),
    ("mu;", "μ"),
    ("multimap;", "⊸"),
    ("mumap;", "⊸"),
    ("nGg;", "⋙̸"),
    ("nGt;", "≫⃒"),
    ("nGtv;", "≫̸"),
    ("nLeftarrow;", "⇍"),
    ("nLeftrightarrow;", "⇎"),
    ("nLl;", "⋘̸"),
    ("nLt;", "≪⃒"),
    ("nLtv;", "≪̸"),
    ("nRightarrow;", "⇏"),
    ("nVDash;", "⊯"),
    ("nVdash;", "⊮"),
    ("nabla;", "∇"),
    ("nacute;", "ń"),
    ("nang;", "∠⃒"),
    ("nap;", "≉"),
    ("napE;", "⩰̸"),
    ("napid;", "≋̸"),
    ("napos;", "ŉ"),
    ("napprox;", "≉"),
    ("natur;", "♮"),
    ("natural;", "♮"),
    ("naturals;", "ℕ"),
    ("nbsp", "\u{A0}"),
    ("nbsp;", "\u{A0}"),
    ("nbump;", "≎̸"),
    ("nbumpe;", "≏̸"),
    ("ncap;", "⩃"),
    ("ncaron;", "ň"),
    ("ncedil;", "ņ"),
    ("ncong;", "≇"),
    ("ncongdot;", "⩭̸"),
    ("ncup;", "⩂"),
    ("ncy;", "н"),
    ("ndash;", "–"),
    ("ne;", "≠"),
    ("neArr;", "⇗"),
    ("nearhk;", "⤤"),
    ("nearr;", "↗"),
    ("nearrow;", "↗"),
    ("nedot;", "≐̸"),
    ("nequiv;", "≢"),
    ("nesear;", "⤨"),
    ("nesim;", "≂̸"),
    ("nexist;", "∄"),
    ("nexists;", "∄"),
    ("nfr;", "𝔫"),
    ("ngE;", "≧̸"),
    ("nge;", "≱"),
    ("ngeq;", "≱"),
    ("ngeqq;", "≧̸"),
    ("ngeqslant;", "⩾̸"),
    ("nges;", "⩾̸"),
    ("ngsim;", "≵"),
    ("ngt;", "≯"),
    ("ngtr;", "≯"),
    ("nhArr;", "⇎"),
    ("nharr;", "↮"),
    ("nhpar;", "⫲"),
    ("ni;", "∋"),
    ("nis;", "⋼"),
    ("nisd;", "⋺"),
    ("niv;", "∋"),
    ("njcy;", "њ"),
    ("nlArr;", "⇍"),
    ("nlE;", "≦̸"),
    ("nlarr;", "↚"),
    ("nldr;", "‥"),
    ("nle;", "≰"),
    ("nleftarrow;", "↚"),
    ("nleftrightarrow;", "↮"),
    ("nleq;", "≰"),
    ("nleqq;", "≦̸"),
    ("nleqslant;", "⩽̸"),
    ("nles;", "⩽̸"),
    ("nless;", "≮"),
    ("nlsim;", "≴"),
    ("nlt;", "≮"),
    ("nltri;", "⋪"),
    ("nltrie;", "⋬"),
    ("nmid;", "∤"),
    ("nopf;", "𝕟"),
    ("not", "¬"),
    ("not;", "¬"),
    ("notin;", "∉"),
    ("notinE;", "⋹̸"),
    ("notindot;", "⋵̸"),
    ("notinva;", "∉"),
    ("notinvb;", "⋷"),
    ("notinvc;", "⋶"),
    ("notni;", "∌"),
    ("notniva;", "∌"),
    ("notnivb;", "⋾"),
    ("notnivc;", "⋽"),
    ("npar;", "∦"),
    ("nparallel;", "∦"),
    ("nparsl;", "⫽⃥"),
    ("npart;", "∂̸"),
    ("npolint;", "⨔"),
    ("npr;", "⊀"),
    ("nprcue;", "⋠"),
    ("npre;", "⪯̸"),
    ("nprec;", "⊀"),
    ("npreceq;", "⪯̸"),
    ("nrArr;", "⇏"),
    ("nrarr;", "↛"),
    ("nrarrc;", "⤳̸"),
    ("nrarrw;", "↝̸"),
    ("nrightarrow;", "↛"),
    ("nrtri;", "⋫"),
    ("nrtrie;", "⋭"),
    ("nsc;", "⊁"),
    ("nsccue;", "⋡"),
    ("nsce;", "⪰̸"),
    ("nscr;", "𝓃"),
    ("nshortmid;", "∤"),
    ("nshortparallel;", "∦"),
    ("nsim;", "≁"),
    ("nsime;", "≄"),
    ("nsimeq;", "≄"),
    ("nsmid;", "∤"),
    ("nspar;", "∦"),
    ("nsqsube;", "⋢"),
    ("nsqsupe;", "⋣"),
    ("nsub;", "⊄"),
    ("nsubE;", "⫅̸"),
    ("nsube;", "⊈"),
    ("nsubset;", "⊂⃒"),
    ("nsubseteq;", "⊈"),
    ("nsubseteqq;", "⫅̸"),
    ("nsucc;", "⊁"),
    ("nsucceq;", "⪰̸"),
    ("nsup;", "⊅"),
    ("nsupE;", "⫆̸"),
    ("nsupe;", "⊉"),
    ("nsupset;", "⊃⃒"),
    ("nsupseteq;", "⊉"),
    ("nsupseteqq;", "⫆̸"),
    ("ntgl;", "≹"),
    ("ntilde", "ñ"),
    ("ntilde;", "ñ"),
    ("ntlg;", "≸"),
    ("ntriangleleft;", "⋪"),
    ("ntrianglelefteq;", "⋬"),
    ("ntriangleright;", "⋫"),
    ("ntrianglerighteq;", "⋭"),
    ("nu;", "ν"),
    ("num;", "#"),
    ("numero;", "№"),
    ("numsp;", "\u{2007}"),
    ("nvDash;", "⊭"),
    ("nvHarr;", "⤄"),
    ("nvap;", "≍⃒"),
    ("nvdash;", "⊬"),
    ("nvge;", "≥⃒"),
    ("nvgt;", ">⃒"),
    ("nvinfin;", "⧞"),
    ("nvlArr;", "⤂"),
    ("nvle;", "≤⃒"),
    ("nvlt;", "<⃒"),
    ("nvltrie;", "⊴⃒"),
    ("nvrArr;", "⤃"),
    ("nvrtrie;", "⊵⃒"),
    ("nvsim;", "∼⃒"),
    ("nwArr;", "⇖"),
    ("nwarhk;", "⤣"),
    ("nwarr;", "↖"),
    ("nwarrow;", "↖"),
    ("nwnear;", "⤧"),
    ("oS;", "Ⓢ"),
    ("oacute", "ó"),
    ("oacute;", "ó"),
    ("oast;", "⊛"),
    ("ocir;", "⊚"),
    ("ocirc", "ô"),
    ("ocirc;", "ô"),
    ("ocy;", "о"),
    ("odash;", "⊝"),
    ("odblac;", "ő"),
    ("odiv;", "⨸"),
    ("odot;", "⊙"),
    ("odsold;", "⦼"),
    ("oelig;", "œ"),
    ("ofcir;", "⦿"),
    ("ofr;", "𝔬"),
    ("ogon;", "˛"),
    ("ograve", "ò"),
    ("ograve;", "ò"),
    ("ogt;", "⧁"),
    ("ohbar;", "⦵"),
    ("ohm;", "Ω"),
    ("oint;", "∮"),
    ("olarr;", "↺"),
    ("olcir;", "⦾"),
    ("olcross;", "⦻"),
    ("oline;", "‾"),
    ("olt;", "⧀"),
    ("omacr;", "ō"),
    ("omega;", "ω"),
    ("omicron;", "ο"),
    ("omid;", "⦶"),
    ("ominus;", "⊖"),
    ("oopf;", "𝕠"),
    ("opar;", "⦷"),
    ("operp;", "⦹"),
    ("oplus;", "⊕"),
    ("or;", "∨"),
    ("orarr;", "↻"),
    ("ord;", "⩝"),
    ("order;", "ℴ"),
    ("orderof;", "ℴ"),
    ("ordf", "ª"),
    ("ordf;", "ª"),
    ("ordm", "º"),
    ("ordm;", "º"),
    ("origof;", "⊶"),
    ("oror;", "⩖"),
    ("orslope;", "⩗"),
    ("orv;", "⩛"),
    ("oscr;", "ℴ"),
    ("oslash", "ø"),
    ("oslash;", "ø"),
    ("osol;", "⊘"),
    ("otilde", "õ"),
    ("otilde;", "õ"),
    ("otimes;", "⊗"),
    ("otimesas;", "⨶"),
    ("ouml", "ö"),
    ("ouml;", "ö"),
    ("ovbar;", "⌽"),
    ("par;", "∥"),
    ("para", "¶"),
    ("para;", "¶"),
    ("parallel;", "∥"),
    ("parsim;", "⫳"),
    ("parsl;", "⫽"),
    ("part;", "∂"),
    ("pcy;", "п"),
    ("percnt;", "%"),
    ("period;", "."),
    ("permil;", "‰"),
    ("perp;", "⊥"),
    ("pertenk;", "‱"),
    ("pfr;", "𝔭"),
    ("phi;", "φ"),
    ("phiv;", "ϕ"),
    ("phmmat;", "ℳ"),
    ("phone;", "☎"),
    ("pi;", "π"),
    ("pitchfork;", "⋔"),
    ("piv;", "ϖ"),
    ("planck;", "ℏ"),
    ("planckh;", "ℎ"),
    ("plankv;", "ℏ"),
    ("plus;", "+"),
    ("plusacir;", "⨣"),
    ("plusb;", "⊞"),
    ("pluscir;", "⨢"),
    ("plusdo;", "∔"),
    ("plusdu;", "⨥"),
    ("pluse;", "⩲"),
    ("plusmn", "±"),
    ("plusmn;", "±"),
    ("plussim;", "⨦"),
    ("plustwo;", "⨧"),
    ("pm;", "±"),
    ("pointint;", "⨕"),
    ("popf;", "𝕡"),
    ("pound", "£"),
    ("pound;", "£"),
    ("pr;", "≺"),
    ("prE;", "⪳"),
    ("prap;", "⪷"),
    ("prcue;", "≼"),
    ("pre;", "⪯"),
    ("prec;", "≺"),
    ("precapprox;", "⪷"),
    ("preccurlyeq;", "≼"),
    ("preceq;", "⪯"),
    ("precnapprox;", "⪹"),
    ("precneqq;", "⪵"),
    ("precnsim;", "⋨"),
    ("precsim;", "≾"),
    ("prime;", "′"),
    ("primes;", "ℙ"),
    ("prnE;", "⪵"),
    ("prnap;", "⪹"),
    ("prnsim;", "⋨"),
    ("prod;", "∏"),
    ("profalar;", "⌮"),
    ("profline;", "⌒"),
    ("profsurf;", "⌓"),
    ("prop;", "∝"),
    ("propto;", "∝"),
    ("prsim;", "≾"),
    ("prurel;", "⊰"),
    ("pscr;", "𝓅"),
    ("psi;", "ψ"),
    ("puncsp;", "\u{2008}"),
    ("qfr;", "𝔮"),
    ("qint;", "⨌"),
    ("qopf;", "𝕢"),
    ("qprime;", "⁗"),
    ("qscr;", "𝓆"),
    ("quaternions;", "ℍ"),
    ("quatint;", "⨖"),
    ("quest;", "?"),
    ("questeq;", "≟"),
    ("quot", "\""),
    ("quot;", "\""),
    ("rAarr;", "⇛"),
    ("rArr;", "⇒"),
    ("rAtail;", "⤜"),
    ("rBarr;", "⤏"),
    ("rHar;", "⥤"),
    ("race;", "∽̱"),
    ("racute;", "ŕ"),
    ("radic;", "√"),
    ("raemptyv;", "⦳"),
    ("rang;", "⟩"),
    ("rangd;", "⦒"),
    ("range;", "⦥"),
    ("rangle;", "⟩"),
    ("raquo", "»"),
    ("raquo;", "»"),
    ("rarr;", "→"),
    ("rarrap;", "⥵"),
    ("rarrb;", "⇥"),
    ("rarrbfs;", "⤠"),
    ("rarrc;", "⤳"),
    ("rarrfs;", "⤞"),
    ("rarrhk;", "↪"),
    ("rarrlp;", "↬"),
    ("rarrpl;", "⥅"),
    ("rarrsim;", "⥴"),
    ("rarrtl;", "↣"),
    ("rarrw;", "↝"),
    ("ratail;", "⤚"),
    ("ratio;", "∶"),
    ("rationals;", "ℚ"),
    ("rbarr;", "⤍"),
    ("rbbrk;", "❳"),
    ("rbrace;", "}"),
    ("rbrack;", "]"),
    ("rbrke;", "⦌"),
    ("rbrksld;", "⦎"),
    ("rbrkslu;", "⦐"),
    ("rcaron;", "ř"),
    ("rcedil;", "ŗ"),
    ("rceil;", "⌉"),
    ("rcub;", "}"),
    ("rcy;", "р"),
    ("rdca;", "⤷"),
    ("rdldhar;", "⥩"),
    ("rdquo;", "”"),
    ("rdquor;", "”"),
    ("rdsh;", "↳"),
    ("real;", "ℜ"),
    ("realine;", "ℛ"),
    ("realpart;", "ℜ"),
    ("reals;", "ℝ"),
    ("rect;", "▭"),
    ("reg", "®"),
    ("reg;", "®"),
    ("rfisht;", "⥽"),
    ("rfloor;", "⌋"),
    ("rfr;", "𝔯"),
    ("rhard;", "⇁"),
    ("rharu;", "⇀"),
    ("rharul;", "⥬"),
    ("rho;", "ρ"),
    ("rhov;", "ϱ"),
    ("rightarrow;", "→"),
    ("rightarrowtail;", "↣"),
    ("rightharpoondown;", "⇁"),
    ("rightharpoonup;", "⇀"),
    ("rightleftarrows;", "⇄"),
    ("rightleftharpoons;", "⇌"),
    ("rightrightarrows;", "⇉"),
    ("rightsquigarrow;", "↝"),
    ("rightthreetimes;", "⋌"),
    ("ring;", "˚"),
    ("risingdotseq;", "≓"),
    ("rlarr;", "⇄"),
    ("rlhar;", "⇌"),
    ("rlm;", "‏"),
    ("rmoust;", "⎱"),
    ("rmoustache;", "⎱"),
    ("rnmid;", "⫮"),
    ("roang;", "⟭"),
    ("roarr;", "⇾"),
    ("robrk;", "⟧"),
    ("ropar;", "⦆"),
    ("ropf;", "𝕣"),
    ("roplus;", "⨮"),
    ("rotimes;", "⨵"),
    ("rpar;", ")"),
    ("rpargt;", "⦔"),
    ("rppolint;", "⨒"),
    ("rrarr;", "⇉"),
    ("rsaquo;", "›"),
    ("rscr;", "𝓇"),
    ("rsh;", "↱"),
    ("rsqb;", "]"),
    ("rsquo;", "’"),
    ("rsquor;", "’"),
    ("rthree;", "⋌"),
    ("rtimes;", "⋊"),
    ("rtri;", "▹"),
    ("rtrie;", "⊵"),
    ("rtrif;", "▸"),
    ("rtriltri;", "⧎"),
    ("ruluhar;", "⥨"),
    ("rx;", "℞"),
    ("sacute;", "ś"),
    ("sbquo;", "‚"),
    ("sc;", "≻"),
    ("scE;", "⪴"),
    ("scap;", "⪸"),
    ("scaron;", "š"),
    ("sccue;", "≽"),
    ("sce;", "⪰"),
    ("scedil;", "ş"),
    ("scirc;", "ŝ"),
    ("scnE;", "⪶"),
    ("scnap;", "⪺"),
    ("scnsim;", "⋩"),
    ("scpolint;", "⨓"),
    ("scsim;", "≿"),
    ("scy;", "с"),
    ("sdot;", "⋅"),
    ("sdotb;", "⊡"),
    ("sdote;", "⩦"),
    ("seArr;", "⇘"),
    ("searhk;", "⤥"),
    ("searr;", "↘"),
    ("searrow;", "↘"),
    ("sect", "§"),
    ("sect;", "§"),
    ("semi;", ";"),
    ("seswar;", "⤩"),
    ("setminus;", "∖"),
    ("setmn;", "∖"),
    ("sext;", "✶"),
    ("sfr;", "𝔰"),
    ("sfrown;", "⌢"),
    ("sharp;", "♯"),
    ("shchcy;", "щ"),
    ("shcy;", "ш"),
    ("shortmid;", "∣"),
    ("shortparallel;", "∥"),
    ("shy", "\u{AD}"),
    ("shy;", "\u{AD}"),
    ("sigma;", "σ"),
    ("sigmaf;", "ς"),
    ("sigmav;", "ς"),
    ("sim;", "∼"),
    ("simdot;", "⩪"),
    ("sime;", "≃"),
    ("simeq;", "≃"),
    ("simg;", "⪞"),
    ("simgE;", "⪠"),
    ("siml;", "⪝"),
    ("simlE;", "⪟"),
    ("simne;", "≆"),
    ("simplus;", "⨤"),
    ("simrarr;", "⥲"),
    ("slarr;", "←"),
    ("smallsetminus;", "∖"),
    ("smashp;", "⨳"),
    ("smeparsl;", "⧤"),
    ("smid;", "∣"),
    ("smile;", "⌣"),
    ("smt;", "⪪"),
    ("smte;", "⪬"),
    ("smtes;", "⪬︀"),
    ("softcy;", "ь"),
    ("sol;", "/"),
    ("solb;", "⧄"),
    ("solbar;", "⌿"),
    ("sopf;", "𝕤"),
    ("spades;", "♠"),
    ("spadesuit;", "♠"),
    ("spar;", "∥"),
    ("sqcap;", "⊓"),
    ("sqcaps;", "⊓︀"),
    ("sqcup;", "⊔"),
    ("sqcups;", "⊔︀"),
    ("sqsub;", "⊏"),
    ("sqsube;", "⊑"),
    ("sqsubset;", "⊏"),
    ("sqsubseteq;", "⊑"),
    ("sqsup;", "⊐"),
    ("sqsupe;", "⊒"),
    ("sqsupset;", "⊐"),
    ("sqsupseteq;", "⊒"),
    ("squ;", "□"),
    ("square;", "□"),
    ("squarf;", "▪"),
    ("squf;", "▪"),
    ("srarr;", "→"),
    ("sscr;", "𝓈"),
    ("ssetmn;", "∖"),
    ("ssmile;", "⌣"),
    ("sstarf;", "⋆"),
    ("star;", "☆"),
    ("starf;", "★"),
    ("straightepsilon;", "ϵ"),
    ("straightphi;", "ϕ"),
    ("strns;", "¯"),
    ("sub;", "⊂"),
    ("subE;", "⫅"),
    ("subdot;", "⪽"),
    ("sube;", "⊆"),
    ("subedot;", "⫃"),
    ("submult;", "⫁"),
    ("subnE;", "⫋"),
    ("subne;", "⊊"),
    ("subplus;", "⪿"),
    ("subrarr;", "⥹"),
    ("subset;", "⊂"),
    ("subseteq;", "⊆"),
    ("subseteqq;", "⫅"),
    ("subsetneq;", "⊊"),
    ("subsetneqq;", "⫋"),
    ("subsim;", "⫇"),
    ("subsub;", "⫕"),
    ("subsup;", "⫓"),
    ("succ;", "≻"),
    ("succapprox;", "⪸"),
    ("succcurlyeq;", "≽"),
    ("succeq;", "⪰"),
    ("succnapprox;", "⪺"),
    ("succneqq;", "⪶"),
    ("succnsim;", "⋩"),
    ("succsim;", "≿"),
    ("sum;", "∑"),
    ("sung;", "♪"),
    ("sup1", "¹"),
    ("sup1;", "¹"),
    ("sup2", "²"),
    ("sup2;", "²"),
    ("sup3", "³"),
    ("sup3;", "³"),
    ("sup;", "⊃"),
    ("supE;", "⫆"),
    ("supdot;", "⪾"),
    ("supdsub;", "⫘"),
    ("supe;", "⊇"),
    ("supedot;", "⫄"),
    ("suphsol;", "⟉"),
    ("suphsub;", "⫗"),
    ("suplarr;", "⥻"),
    ("supmult;", "⫂"),
    ("supnE;", "⫌"),
    ("supne;", "⊋"),
    ("supplus;", "⫀"),
    ("supset;", "⊃"),
    ("supseteq;", "⊇"),
    ("supseteqq;", "⫆"),
    ("supsetneq;", "⊋"),
    ("supsetneqq;", "⫌"),
    ("supsim;", "⫈"),
    ("supsub;", "⫔"),
    ("supsup;", "⫖"),
    ("swArr;", "⇙"),
    ("swarhk;", "⤦"),
    ("swarr;", "↙"),
    ("swarrow;", "↙"),
    ("swnwar;", "⤪"),
    ("szlig", "ß"),
    ("szlig;", "ß"),
    ("target;", "⌖"),
    ("tau;", "τ"),
    ("tbrk;", "⎴"),
    ("tcaron;", "ť"),
    ("tcedil;", "ţ"),
    ("tcy;", "т"),
    ("tdot;", "⃛"),
    ("telrec;", "⌕"),
    ("tfr;", "𝔱"),
    ("there4;", "∴"),
    ("therefore;", "∴"),
    ("theta;", "θ"),
    ("thetasym;", "ϑ"),
    ("thetav;", "ϑ"),
    ("thickapprox;", "≈"),
    ("thicksim;", "∼"),
    ("thinsp;", "\u{2009}"),
    ("thkap;", "≈"),
    ("thksim;", "∼"),
    ("thorn", "þ"),
    ("thorn;", "þ"),
    ("tilde;", "˜"),
    ("times", "×"),
    ("times;", "×"),
    ("timesb;", "⊠"),
    ("timesbar;", "⨱"),
    ("timesd;", "⨰"),
    ("tint;", "∭"),
    ("toea;", "⤨"),
    ("top;", "⊤"),
    ("topbot;", "⌶"),
    ("topcir;", "⫱"),
    ("topf;", "𝕥"),
    ("topfork;", "⫚"),
    ("tosa;", "⤩"),
    ("tprime;", "‴"),
    ("trade;", "™"),
    ("triangle;", "▵"),
    ("triangledown;", "▿"),
    ("triangleleft;", "◃"),
    ("trianglelefteq;", "⊴"),
    ("triangleq;", "≜"),
    ("triangleright;", "▹"),
    ("trianglerighteq;", "⊵"),
    ("tridot;", "◬"),
    ("trie;", "≜"),
    ("triminus;", "⨺"),
    ("triplus;", "⨹"),
    ("trisb;", "⧍"),
    ("tritime;", "⨻"),
    ("trpezium;", "⏢"),
    ("tscr;", "𝓉"),
    ("tscy;", "ц"),
    ("tshcy;", "ћ"),
    ("tstrok;", "ŧ"),
    ("twixt;", "≬"),
    ("twoheadleftarrow;", "↞"),
    ("twoheadrightarrow;", "↠"),
    ("uArr;", "⇑"),
    ("uHar;", "⥣"),
    ("uacute", "ú"),
    ("uacute;", "ú"),
    ("uarr;", "↑"),
    ("ubrcy;", "ў"),
    ("ubreve;", "ŭ"),
    ("ucirc", "û"),
    ("ucirc;", "û"),
    ("ucy;", "у"),
    ("udarr;", "⇅"),
    ("udblac;", "ű"),
    ("udhar;", "⥮"),
    ("ufisht;", "⥾"),
    ("ufr;", "𝔲"),
    ("ugrave", "ù"),
    ("ugrave;", "ù"),
    ("uharl;", "↿"),
    ("uharr;", "↾"),
    ("uhblk;", "▀"),
    ("ulcorn;", "⌜"),
    ("ulcorner;", "⌜"),
    ("ulcrop;", "⌏"),
    ("ultri;", "◸"),
    ("umacr;", "ū"),
    ("uml", "¨"),
    ("uml;", "¨"),
    ("uogon;", "ų"),
    ("uopf;", "𝕦"),
    ("uparrow;", "↑"),
    ("updownarrow;", "↕"),
    ("upharpoonleft;", "↿"),
    ("upharpoonright;", "↾"),
    ("uplus;", "⊎"),
    ("upsi;", "υ"),
    ("upsih;", "ϒ"),
    ("upsilon;", "υ"),
    ("upuparrows;", "⇈"),
    ("urcorn;", "⌝"),
    ("urcorner;", "⌝"),
    ("urcrop;", "⌎"),
    ("uring;", "ů"),
    ("urtri;", "◹"),
    ("uscr;", "𝓊"),
    ("utdot;", "⋰"),
    ("utilde;", "ũ"),
    ("utri;", "▵"),
    ("utrif;", "▴"),
    ("uuarr;", "⇈"),
    ("uuml", "ü"),
    ("uuml;", "ü"),
    ("uwangle;", "⦧"),
    ("vArr;", "⇕"),
    ("vBar;", "⫨"),
    ("vBarv;", "⫩"),
    ("vDash;", "⊨"),
    ("vangrt;", "⦜"),
    ("varepsilon;", "ϵ"),
    ("varkappa;", "ϰ"),
    ("varnothing;", "∅"),
    ("varphi;", "ϕ"),
    ("varpi;", "ϖ"),
    ("varpropto;", "∝"),
    ("varr;", "↕"),
    ("varrho;", "ϱ"),
    ("varsigma;", "ς"),
    ("varsubsetneq;", "⊊︀"),
    ("varsubsetneqq;", "⫋︀"),
    ("varsupsetneq;", "⊋︀"),
    ("varsupsetneqq;", "⫌︀"),
    ("vartheta;", "ϑ"),
    ("vartriangleleft;", "⊲"),
    ("vartriangleright;", "⊳"),
    ("vcy;", "в"),
    ("vdash;", "⊢"),
    ("vee;", "∨"),
    ("veebar;", "⊻"),
    ("veeeq;", "≚"),
    ("vellip;", "⋮"),
    ("verbar;", "|"),
    ("vert;", "|"),
    ("vfr;", "𝔳"),
    ("vltri;", "⊲"),
    ("vnsub;", "⊂⃒"),
    ("vnsup;", "⊃⃒"),
    ("vopf;", "𝕧"),
    ("vprop;", "∝"),
    ("vrtri;", "⊳"),
    ("vscr;", "𝓋"),
    ("vsubnE;", "⫋︀"),
    ("vsubne;", "⊊︀"),
    ("vsupnE;", "⫌︀"),
    ("vsupne;", "⊋︀"),
    ("vzigzag;", "⦚"),
    ("wcirc;", "ŵ"),
    ("wedbar;", "⩟"),
    ("wedge;", "∧"),
    ("wedgeq;", "≙"),
    ("weierp;", "℘"),
    ("wfr;", "𝔴"),
    ("wopf;", "𝕨"),
    ("wp;", "℘"),
    ("wr;", "≀"),
    ("wreath;", "≀"),
    ("wscr;", "𝓌"),
    ("xcap;", "⋂"),
    ("xcirc;", "◯"),
    ("xcup;", "⋃"),
    ("xdtri;", "▽"),
    ("xfr;", "𝔵"),
    ("xhArr;", "⟺"),
    ("xharr;", "⟷"),
    ("xi;", "ξ"),
    ("xlArr;", "⟸"),
    ("xlarr;", "⟵"),
    ("xmap;", "⟼"),
    ("xnis;", "⋻"),
    ("xodot;", "⨀"),
    ("xopf;", "𝕩"),
    ("xoplus;", "⨁"),
    ("xotime;", "⨂"),
    ("xrArr;", "⟹"),
    ("xrarr;", "⟶"),
    ("xscr;", "𝓍"),
    ("xsqcup;", "⨆"),
    ("xuplus;", "⨄"),
    ("xutri;", "△"),
    ("xvee;", "⋁"),
    ("xwedge;", "⋀"),
    ("yacute", "ý"),
    ("yacute;", "ý"),
    ("yacy;", "я"),
    ("ycirc;", "ŷ"),
    ("ycy;", "ы"),
    ("yen", "¥"),
    ("yen;", "¥"),
    ("yfr;", "𝔶"),
    ("yicy;", "ї"),
    ("yopf;", "𝕪"),
    ("yscr;", "𝓎"),
    ("yucy;", "ю"),
    ("yuml", "ÿ"),
    ("yuml;", "ÿ"),
    ("zacute;", "ź"),
    ("zcaron;", "ž"),
    ("zcy;", "з"),
    ("zdot;", "ż"),
    ("zeetrf;", "ℨ"),
    ("zeta;", "ζ"),
    ("zfr;", "𝔷"),
    ("zhcy;", "ж"),
    ("zigrarr;", "⇝"),
    ("zopf;", "𝕫"),
    ("zscr;", "𝓏"),
    ("zwj;", "‍"),
    ("zwnj;", "‌"),
];

#[derive(Clone, Copy)]
enum CharRef {
    Static(&'static str),
    Char(char),
}

impl CharRef {
    fn push_to(self, out: &mut String) {
        match self {
            CharRef::Static(s) => out.push_str(s),
            CharRef::Char(c) => out.push(c),
        }
    }
}

/// HTML5 numeric character reference conversion: windows-1252 C1 mapping and
/// U+FFFD replacement for NUL, surrogates, and out-of-range code points.
fn numeric_char(code: u32) -> char {
    let code = match code {
        0x80 => 0x20AC,
        0x82 => 0x201A,
        0x83 => 0x0192,
        0x84 => 0x201E,
        0x85 => 0x2026,
        0x86 => 0x2020,
        0x87 => 0x2021,
        0x88 => 0x02C6,
        0x89 => 0x2030,
        0x8A => 0x0160,
        0x8B => 0x2039,
        0x8C => 0x0152,
        0x8E => 0x017D,
        0x91 => 0x2018,
        0x92 => 0x2019,
        0x93 => 0x201C,
        0x94 => 0x201D,
        0x95 => 0x2022,
        0x96 => 0x2013,
        0x97 => 0x2014,
        0x98 => 0x02DC,
        0x99 => 0x2122,
        0x9A => 0x0161,
        0x9B => 0x203A,
        0x9C => 0x0153,
        0x9E => 0x017E,
        0x9F => 0x0178,
        _ => code,
    };
    if code == 0
        || (0xD800..=0xDFFF).contains(&code)
        || code > 0x10FFFF
        || char::from_u32(code).is_none()
    {
        '\u{FFFD}'
    } else {
        char::from_u32(code).unwrap_or('\u{FFFD}')
    }
}

fn decode_numeric_ref(rest: &str) -> Option<(CharRef, usize)> {
    let bytes = rest.as_bytes();
    if bytes.first() != Some(&b'#') {
        return None;
    }
    let mut i = 1;
    let mut radix: u32 = 10;
    if matches!(bytes.get(i), Some(b'x') | Some(b'X')) {
        radix = 16;
        i += 1;
    }
    let digits_start = i;
    let mut value: u32 = 0;
    let mut overflow = false;
    while i < bytes.len() {
        let b = bytes[i];
        let digit = match b {
            b'0'..=b'9' => Some(u32::from(b - b'0')),
            b'a'..=b'f' if radix == 16 => Some(u32::from(b - b'a') + 10),
            b'A'..=b'F' if radix == 16 => Some(u32::from(b - b'A') + 10),
            _ => None,
        };
        let Some(d) = digit else { break };
        if !overflow {
            value = value.saturating_mul(radix).saturating_add(d);
            if value > 0x10FFFF {
                overflow = true;
            }
        }
        i += 1;
    }
    if i == digits_start {
        return None;
    }
    let mut consumed = i;
    if bytes.get(i) == Some(&b';') {
        consumed += 1;
    }
    let code = if overflow { 0x110000 } else { value };
    Some((CharRef::Char(numeric_char(code)), consumed))
}

fn lookup_named(key: &str) -> Option<&'static str> {
    NAMED_ENTITIES
        .binary_search_by(|probe| probe.0.as_bytes().cmp(key.as_bytes()))
        .ok()
        .map(|idx| NAMED_ENTITIES[idx].1)
}

/// Decode one character reference beginning immediately after `&`.
/// Returns the replacement text and how many bytes of `rest` were consumed.
fn decode_char_ref(rest: &str, in_attribute: bool) -> Option<(CharRef, usize)> {
    let bytes = rest.as_bytes();
    let first = *bytes.first()?;
    if first == b'#' {
        return decode_numeric_ref(rest);
    }
    if !first.is_ascii_alphanumeric() {
        return None;
    }
    // All named references are ASCII alphanumeric with an optional trailing ';'.
    let mut alnum = 0usize;
    while alnum < bytes.len() && alnum < 34 && bytes[alnum].is_ascii_alphanumeric() {
        alnum += 1;
    }
    if alnum == 0 {
        return None;
    }
    if bytes.get(alnum) == Some(&b';') {
        let key = &rest[..alnum + 1];
        if let Some(value) = lookup_named(key) {
            return Some((CharRef::Static(value), alnum + 1));
        }
    }
    // Longest legacy (semicolon-less) prefix match.
    let mut len = alnum.min(32);
    while len > 0 {
        let key = &rest[..len];
        if let Some(value) = lookup_named(key) {
            if !key.ends_with(';') {
                let next = rest[len..].chars().next();
                if in_attribute
                    && next.map_or(false, |c| c.is_ascii_alphanumeric() || c == '=')
                {
                    // Historical attribute quirk: flush literally.
                    return None;
                }
                return Some((CharRef::Static(value), len));
            }
        }
        len -= 1;
    }
    None
}

fn decode_char_refs(input: &str, in_attribute: bool) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let Some(rel) = input[i..].find('&') else {
            out.push_str(&input[i..]);
            break;
        };
        let amp = i + rel;
        out.push_str(&input[i..amp]);
        if let Some((value, used)) = decode_char_ref(&input[amp + 1..], in_attribute) {
            value.push_to(&mut out);
            i = amp + 1 + used;
        } else {
            out.push('&');
            i = amp + 1;
        }
    }
    out
}

/// Decode named and numeric HTML character references. This convenience
/// helper uses the attribute-value rule for legacy references without a
/// semicolon (the tokenizer applies the text rule in data/RCDATA state).
pub fn decode_entities(input: &str) -> String {
    decode_char_refs(input, true)
}

// ---------------------------------------------------------------------------
// Tokenizer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ns {
    Html,
    Svg,
    Math,
}

#[derive(Clone)]
struct TokenFrame {
    name: String,
    ns: Ns,
    /// Children of this element are processed with HTML rules (HTML element,
    /// HTML integration point, or MathML text integration point).
    child_html: bool,
    /// This element is a MathML text integration point (mi/mo/mn/ms/mtext).
    math_text: bool,
}

const BREAKOUT_START_TAGS: &[&str] = &[
    "b", "big", "blockquote", "body", "br", "center", "code", "dd", "div", "dl", "dt", "em",
    "embed", "h1", "h2", "h3", "h4", "h5", "h6", "head", "hr", "i", "img", "li", "listing",
    "menu", "meta", "nobr", "ol", "p", "pre", "ruby", "s", "small", "span", "strong", "strike",
    "sub", "sup", "table", "tt", "u", "ul", "var",
];

const HTML_SPECIAL_TOKENS: &[&str] = &[
    "address", "applet", "area", "article", "aside", "base", "basefont", "bgsound", "blockquote",
    "body", "br", "button", "caption", "center", "col", "colgroup", "dd", "details", "dir", "div",
    "dl", "dt", "embed", "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset",
    "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hgroup", "hr", "html", "iframe", "img",
    "input", "li", "link", "listing", "main", "marquee", "menu", "meta", "nav", "noembed",
    "noframes", "noscript", "object", "ol", "p", "param", "plaintext", "pre", "script", "search",
    "section", "select", "source", "style", "summary", "table", "tbody", "td", "template",
    "textarea", "tfoot", "th", "thead", "title", "tr", "track", "ul", "wbr", "xmp",
];

fn find_raw_generic(rest: &str, tag: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    let tb = tag.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let Some(off) = bytes[i..].iter().position(|&b| b == b'<') else {
            return None;
        };
        i += off;
        if i + 2 + tb.len() <= bytes.len()
            && bytes[i + 1] == b'/'
            && bytes[i + 2..i + 2 + tb.len()].eq_ignore_ascii_case(tb)
        {
            let after = bytes.get(i + 2 + tb.len()).copied();
            if after.map_or(true, |b| {
                is_html_ws_byte(b) || b == b'/' || b == b'>'
            }) {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

/// Find the appropriate `</script` end tag, honoring the escaped and
/// double-escaped script data states (`<!--` and nested `<script>`).
fn find_script_end(rest: &str) -> Option<usize> {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum ScriptState {
        Normal,
        Escaped,
        DoubleEscaped,
    }
    let bytes = rest.as_bytes();
    let tb = b"script";
    let mut state = ScriptState::Normal;
    let mut i = 0usize;
    while i < bytes.len() {
        match state {
            ScriptState::Normal => {
                if bytes[i] == b'<' {
                    if bytes[i..].starts_with(b"<!--") {
                        state = ScriptState::Escaped;
                        i += 4;
                        continue;
                    }
                    if i + 2 + tb.len() <= bytes.len()
                        && bytes[i + 1] == b'/'
                        && bytes[i + 2..i + 2 + tb.len()].eq_ignore_ascii_case(tb)
                    {
                        let after = bytes.get(i + 2 + tb.len()).copied();
                        if after.map_or(true, |b| {
                            is_html_ws_byte(b) || b == b'/' || b == b'>'
                        }) {
                            return Some(i);
                        }
                    }
                }
                i += 1;
            }
            ScriptState::Escaped => {
                if bytes[i..].starts_with(b"-->") {
                    state = ScriptState::Normal;
                    i += 3;
                    continue;
                }
                if bytes[i] == b'<' {
                    if bytes[i..].starts_with(b"<!--") {
                        i += 4;
                        continue;
                    }
                    if i + 2 + tb.len() <= bytes.len()
                        && bytes[i + 1] == b'/'
                        && bytes[i + 2..i + 2 + tb.len()].eq_ignore_ascii_case(tb)
                    {
                        let after = bytes.get(i + 2 + tb.len()).copied();
                        if after.map_or(true, |b| {
                            is_html_ws_byte(b) || b == b'/' || b == b'>'
                        }) {
                            return Some(i);
                        }
                    }
                    if i + 1 + tb.len() <= bytes.len()
                        && bytes[i + 1..i + 1 + tb.len()].eq_ignore_ascii_case(tb)
                    {
                        let after = bytes.get(i + 1 + tb.len()).copied();
                        if after.map_or(true, |b| {
                            is_html_ws_byte(b) || b == b'/' || b == b'>'
                        }) {
                            state = ScriptState::DoubleEscaped;
                            i += 1 + tb.len();
                            continue;
                        }
                    }
                }
                i += 1;
            }
            ScriptState::DoubleEscaped => {
                if bytes[i..].starts_with(b"-->") {
                    state = ScriptState::Normal;
                    i += 3;
                    continue;
                }
                if bytes[i] == b'<'
                    && i + 2 + tb.len() <= bytes.len()
                    && bytes[i + 1] == b'/'
                    && bytes[i + 2..i + 2 + tb.len()].eq_ignore_ascii_case(tb)
                {
                    let after = bytes.get(i + 2 + tb.len()).copied();
                    if after.map_or(true, |b| {
                        is_html_ws_byte(b) || b == b'/' || b == b'>'
                    }) {
                        state = ScriptState::Escaped;
                        i += 2 + tb.len();
                        continue;
                    }
                }
                i += 1;
            }
        }
    }
    None
}

pub struct Tokenizer<'a> {
    input: Cow<'a, str>,
    pos: usize,
    raw_tag: Option<(String, RawKind)>,
    frames: Vec<TokenFrame>,
    frame_counts: std::collections::HashMap<String, usize>,
}

impl<'a> Tokenizer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input: preprocess_input(input),
            pos: 0,
            raw_tag: None,
            frames: Vec::new(),
            frame_counts: std::collections::HashMap::new(),
        }
    }

    fn src(&self) -> &str {
        self.input.as_ref()
    }

    fn rest(&self) -> &str {
        &self.src()[self.pos..]
    }

    fn starts_markup(s: &str) -> bool {
        if s.starts_with("<!--")
            || s.starts_with("<!")
            || s.starts_with("</")
            || s.starts_with("<?")
        {
            return true;
        }
        let mut chars = s.chars();
        matches!((chars.next(), chars.next()), (Some('<'), Some(c)) if c.is_ascii_alphabetic())
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            if is_html_ws_char(c) {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }

    fn current_child_html(&self) -> bool {
        self.frames.last().map_or(true, |f| f.child_html)
    }

    fn current_cdata_allowed(&self) -> bool {
        self.frames.last().map_or(false, |f| f.ns != Ns::Html)
    }

    fn push_frame(&mut self, frame: TokenFrame) {
        *self
            .frame_counts
            .entry(frame.name.to_ascii_lowercase())
            .or_insert(0) += 1;
        self.frames.push(frame);
    }

    fn pop_frame(&mut self) -> Option<TokenFrame> {
        let frame = self.frames.pop()?;
        let key = frame.name.to_ascii_lowercase();
        if let Some(count) = self.frame_counts.get_mut(&key) {
            *count -= 1;
            if *count == 0 {
                self.frame_counts.remove(&key);
            }
        }
        Some(frame)
    }

    fn truncate_frames(&mut self, len: usize) {
        if len >= self.frames.len() {
            return;
        }
        let removed: Vec<TokenFrame> = self.frames[len..].to_vec();
        self.frames.truncate(len);
        for frame in removed {
            let key = frame.name.to_ascii_lowercase();
            if let Some(count) = self.frame_counts.get_mut(&key) {
                *count -= 1;
                if *count == 0 {
                    self.frame_counts.remove(&key);
                }
            }
        }
    }

    fn has_open_frame(&self, name: &str) -> bool {
        self.frame_counts
            .get(&name.to_ascii_lowercase())
            .copied()
            .unwrap_or(0)
            > 0
    }

    fn after_start_tag(&mut self, tag: &Tag) {
        let name = tag.name.as_str();
        let force_foreign = self
            .frames
            .last()
            .map_or(false, |f| f.math_text && matches!(name, "mglyph" | "malignmark"));
        let in_html_rules = self.current_child_html() && !force_foreign;

        let (ns, frame_name) = if in_html_rules {
            let eff = if name == "image" { "img" } else { name };
            let ns = match eff {
                "svg" => Ns::Svg,
                "math" => Ns::Math,
                _ => Ns::Html,
            };
            if ns == Ns::Html {
                if let Some(kind) = raw_kind_for_tag(eff) {
                    self.raw_tag = Some((eff.to_string(), kind));
                }
            }
            (ns, eff.to_string())
        } else if BREAKOUT_START_TAGS.contains(&name) {
            loop {
                let should_pop = match self.frames.last() {
                    Some(f) => f.ns != Ns::Html && !f.child_html,
                    None => false,
                };
                if !should_pop {
                    break;
                }
                self.pop_frame();
            }
            let eff = if name == "image" { "img" } else { name };
            let ns = match eff {
                "svg" => Ns::Svg,
                "math" => Ns::Math,
                _ => Ns::Html,
            };
            if ns == Ns::Html {
                if let Some(kind) = raw_kind_for_tag(eff) {
                    self.raw_tag = Some((eff.to_string(), kind));
                }
            }
            (ns, eff.to_string())
        } else {
            let ns = self.frames.last().map_or(Ns::Html, |f| f.ns);
            (ns, name.to_string())
        };

        let is_void = ns == Ns::Html && VOID_ELEMENTS.contains(&frame_name.as_str());
        let should_push = if ns == Ns::Html {
            !is_void
        } else {
            !tag.self_closing
        };
        if !should_push {
            return;
        }
        let (child_html, math_text) = match ns {
            Ns::Html => (true, false),
            Ns::Svg => (
                matches!(frame_name.as_str(), "foreignobject" | "desc" | "title"),
                false,
            ),
            Ns::Math => {
                if frame_name == "annotation-xml" {
                    let encoding = tag
                        .attrs
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case("encoding"))
                        .and_then(|(_, v)| v.as_deref());
                    (
                        encoding.map_or(false, |v| {
                            v.eq_ignore_ascii_case("text/html")
                                || v.eq_ignore_ascii_case("application/xhtml+xml")
                        }),
                        false,
                    )
                } else if matches!(frame_name.as_str(), "mi" | "mo" | "mn" | "ms" | "mtext") {
                    (true, true)
                } else {
                    (false, false)
                }
            }
        };
        self.push_frame(TokenFrame {
            name: frame_name,
            ns,
            child_html,
            math_text,
        });
    }

    fn after_end_tag(&mut self, name: &str) {
        if !self.has_open_frame(name) {
            return;
        }
        let mut pos = self.frames.len();
        while pos > 0 {
            pos -= 1;
            if self.frames[pos].name.eq_ignore_ascii_case(name) {
                self.truncate_frames(pos);
                return;
            }
            if self.frames[pos].ns == Ns::Html
                && HTML_SPECIAL_TOKENS.contains(&self.frames[pos].name.as_str())
            {
                return;
            }
        }
    }

    fn read_start_tag(&mut self) -> Option<Token> {
        let name_start = self.pos;
        loop {
            let rest = self.rest();
            let Some(c) = rest.chars().next() else {
                self.pos = self.src().len();
                return None;
            };
            if is_html_ws_char(c) || c == '/' || c == '>' {
                break;
            }
            self.pos += c.len_utf8();
        }
        let name = self.src()[name_start..self.pos].to_ascii_lowercase();
        let mut attrs: Vec<(String, Option<String>)> = Vec::new();
        let mut self_closing = false;

        loop {
            self.skip_ws();
            let rest = self.rest();
            let Some(c) = rest.chars().next() else {
                self.pos = self.src().len();
                return None;
            };
            if c == '>' {
                self.pos += 1;
                break;
            }
            if c == '/' {
                self.pos += 1;
                if self.rest().starts_with('>') {
                    self.pos += 1;
                    self_closing = true;
                    break;
                }
                continue;
            }
            let mut attr_name = String::new();
            if c == '=' {
                attr_name.push('=');
                self.pos += 1;
            }
            loop {
                let rest = self.rest();
                let Some(ch) = rest.chars().next() else {
                    self.pos = self.src().len();
                    return None;
                };
                if is_html_ws_char(ch) || ch == '/' || ch == '>' || ch == '=' {
                    break;
                }
                attr_name.push(ch);
                self.pos += ch.len_utf8();
            }
            if attr_name.is_empty() {
                if let Some(ch) = self.rest().chars().next() {
                    attr_name.push(ch);
                    self.pos += ch.len_utf8();
                } else {
                    self.pos = self.src().len();
                    return None;
                }
            }
            let attr_name = attr_name.to_ascii_lowercase();
            self.skip_ws();
            let mut value = None;
            if self.rest().starts_with('=') {
                self.pos += 1;
                self.skip_ws();
                let rest = self.rest();
                let Some(ch) = rest.chars().next() else {
                    self.pos = self.src().len();
                    return None;
                };
                if ch == '"' || ch == '\'' {
                    self.pos += ch.len_utf8();
                    let val_start = self.pos;
                    let Some(rel) = self.rest().find(ch) else {
                        self.pos = self.src().len();
                        return None;
                    };
                    let raw = &self.src()[val_start..val_start + rel];
                    value = Some(decode_char_refs(raw, true));
                    self.pos += rel + ch.len_utf8();
                } else {
                    let val_start = self.pos;
                    loop {
                        let rest = self.rest();
                        let Some(c2) = rest.chars().next() else {
                            self.pos = self.src().len();
                            return None;
                        };
                        if is_html_ws_char(c2) || c2 == '>' {
                            break;
                        }
                        self.pos += c2.len_utf8();
                    }
                    value = Some(decode_char_refs(&self.src()[val_start..self.pos], true));
                }
            }
            // Duplicate attributes: keep the first occurrence.
            if !attrs.iter().any(|(existing, _)| existing == &attr_name) {
                attrs.push((attr_name, value));
            }
        }

        Some(Token::StartTag(Tag {
            name,
            attrs,
            self_closing,
        }))
    }

    fn skip_end_tag_attrs(&mut self) -> bool {
        loop {
            self.skip_ws();
            let rest = self.rest();
            match rest.chars().next() {
                None => return false,
                Some('>') => {
                    self.pos += 1;
                    return true;
                }
                Some('/') => {
                    self.pos += 1;
                    if self.rest().starts_with('>') {
                        self.pos += 1;
                        return true;
                    }
                    continue;
                }
                Some(_) => {
                    let mut consumed = false;
                    loop {
                        let rest = self.rest();
                        let Some(ch) = rest.chars().next() else {
                            return false;
                        };
                        if is_html_ws_char(ch) || ch == '/' || ch == '>' || ch == '=' {
                            break;
                        }
                        self.pos += ch.len_utf8();
                        consumed = true;
                    }
                    if !consumed {
                        if let Some(ch) = self.rest().chars().next() {
                            self.pos += ch.len_utf8();
                        } else {
                            return false;
                        }
                    }
                    self.skip_ws();
                    if self.rest().starts_with('=') {
                        self.pos += 1;
                        self.skip_ws();
                        let rest = self.rest();
                        match rest.chars().next() {
                            None => return false,
                            Some(q @ ('"' | '\'')) => {
                                self.pos += q.len_utf8();
                                let Some(rel) = self.rest().find(q) else {
                                    return false;
                                };
                                self.pos += rel + q.len_utf8();
                            }
                            Some(_) => loop {
                                let rest = self.rest();
                                let Some(ch) = rest.chars().next() else {
                                    return false;
                                };
                                if is_html_ws_char(ch) || ch == '>' {
                                    break;
                                }
                                self.pos += ch.len_utf8();
                            },
                        }
                    }
                }
            }
        }
    }

    /// Parse after an already-consumed `</`. Returns `None` when no token is
    /// emitted (missing end tag name `</>` or an incomplete tag at EOF).
    fn read_end_tag(&mut self) -> Option<Token> {
        let rest = self.rest();
        let Some(first) = rest.chars().next() else {
            self.pos = self.src().len();
            return Some(Token::Text("</".to_string()));
        };
        if first == '>' {
            self.pos += 1;
            return None;
        }
        if first.is_ascii_alphabetic() {
            let name_start = self.pos;
            loop {
                let rest = self.rest();
                let Some(ch) = rest.chars().next() else {
                    self.pos = self.src().len();
                    return None;
                };
                if is_html_ws_char(ch) || ch == '/' || ch == '>' {
                    break;
                }
                self.pos += ch.len_utf8();
            }
            let name = self.src()[name_start..self.pos].to_ascii_lowercase();
            if !self.skip_end_tag_attrs() {
                self.pos = self.src().len();
                return None;
            }
            return Some(Token::EndTag(name));
        }
        // Bogus comment for `</...>` whose first character is not alphabetic.
        let start = self.pos;
        let end = self.rest().find('>').unwrap_or(self.rest().len());
        let content = self.src()[start..start + end].to_string();
        self.pos += end;
        if self.rest().starts_with('>') {
            self.pos += 1;
        }
        Some(Token::Comment(content))
    }

    fn scan_doctype_and_bogus_comment(&mut self) -> Token {
        let after = &self.src()[self.pos + 2..];
        let after_bytes = after.as_bytes();
        let is_doctype = after_bytes.len() >= 7
            && after_bytes[..7].eq_ignore_ascii_case(b"doctype")
            && after_bytes
                .get(7)
                .map(|b| is_html_ws_byte(*b) || *b == b'>')
                .unwrap_or(true);
        self.pos += 2;
        if is_doctype {
            let start = self.pos;
            let mut i = self.pos;
            let mut quote: Option<char> = None;
            while let Some(ch) = self.src()[i..].chars().next() {
                if ch == '\0' {
                    break;
                }
                match quote {
                    Some(q) => {
                        if ch == q {
                            quote = None;
                        }
                    }
                    None => {
                        if ch == '"' || ch == '\'' {
                            quote = Some(ch);
                        } else if ch == '>' {
                            break;
                        }
                    }
                }
                i += ch.len_utf8();
            }
            let content = self.src()[start..i].trim().to_string();
            self.pos = i;
            if self.rest().starts_with('>') {
                self.pos += 1;
            }
            return Token::Doctype(content);
        }
        let start = self.pos;
        let end = self.rest().find('>').unwrap_or(self.rest().len());
        let content = self.src()[start..start + end].to_string();
        self.pos += end;
        if self.rest().starts_with('>') {
            self.pos += 1;
        }
        Token::Comment(content)
    }
}

impl Iterator for Tokenizer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        loop {
            if self.pos >= self.src().len() {
                return None;
            }

            if let Some((tag, kind)) = self.raw_tag.take() {
                let rest = self.rest();
                if kind == RawKind::Plaintext {
                    if rest.is_empty() {
                        return None;
                    }
                    let text = rest.to_string();
                    self.pos = self.src().len();
                    return Some(Token::Text(text));
                }
                let found = match kind {
                    RawKind::Raw if tag == "script" => find_script_end(rest),
                    _ => find_raw_generic(rest, &tag),
                };
                match found {
                    Some(idx) if idx > 0 => {
                        let raw = &rest[..idx];
                        let text = if kind == RawKind::Rcdata {
                            decode_char_refs(raw, false)
                        } else {
                            raw.to_string()
                        };
                        self.pos += idx;
                        if !text.is_empty() {
                            return Some(Token::Text(text));
                        }
                        continue;
                    }
                    Some(_) => {
                        // End tag starts here; parse normally below.
                    }
                    None => {
                        let text = if kind == RawKind::Rcdata {
                            decode_char_refs(rest, false)
                        } else {
                            rest.to_string()
                        };
                        self.pos = self.src().len();
                        if !text.is_empty() {
                            return Some(Token::Text(text));
                        }
                        return None;
                    }
                }
            }

            let rest = self.rest();

            if rest.starts_with("<!--") {
                self.pos += 4;
                if self.rest().starts_with('>') {
                    self.pos += 1;
                    return Some(Token::Comment(String::new()));
                }
                if self.rest().starts_with("->") {
                    self.pos += 2;
                    return Some(Token::Comment(String::new()));
                }
                let start = self.pos;
                let bytes = self.rest().as_bytes();
                let len = bytes.len();
                let mut i = 0usize;
                let mut end = None;
                while i + 2 < len {
                    if bytes[i] == b'-' && bytes[i + 1] == b'-' {
                        if bytes[i + 2] == b'>' {
                            end = Some((i, 3usize));
                            break;
                        }
                        if i + 3 < len && bytes[i + 2] == b'!' && bytes[i + 3] == b'>' {
                            end = Some((i, 4usize));
                            break;
                        }
                    }
                    i += 1;
                }
                return match end {
                    Some((rel, consume)) => {
                        let content = self.src()[start..start + rel].to_string();
                        self.pos = start + rel + consume;
                        Some(Token::Comment(content))
                    }
                    None => {
                        let content = self.src()[start..].to_string();
                        self.pos = self.src().len();
                        Some(Token::Comment(content))
                    }
                };
            }

            if rest.starts_with("<?") {
                // Bogus comment; data includes the leading '?'.
                self.pos += 1;
                let end = self.rest().find('>').unwrap_or(self.rest().len());
                let content = self.src()[self.pos..self.pos + end].to_string();
                self.pos += end;
                if self.rest().starts_with('>') {
                    self.pos += 1;
                }
                return Some(Token::Comment(content));
            }

            if rest.starts_with("<![CDATA[") && self.current_cdata_allowed() {
                self.pos += "<![CDATA[".len();
                let content = match self.rest().find("]]>") {
                    Some(end) => {
                        let content = self.src()[self.pos..self.pos + end].to_string();
                        self.pos += end + 3;
                        content
                    }
                    None => {
                        let content = self.src()[self.pos..].to_string();
                        self.pos = self.src().len();
                        content
                    }
                };
                if content.is_empty() {
                    continue;
                }
                return Some(Token::Text(content));
            }

            if rest.starts_with("<!") {
                return Some(self.scan_doctype_and_bogus_comment());
            }

            if rest.starts_with("</") {
                self.pos += 2;
                match self.read_end_tag() {
                    Some(Token::EndTag(ref name)) => {
                        let name = name.clone();
                        self.after_end_tag(&name);
                        return Some(Token::EndTag(name));
                    }
                    Some(tok) => return Some(tok),
                    None => {
                        if self.pos >= self.src().len() {
                            return None;
                        }
                        continue;
                    }
                }
            }

            if rest.starts_with('<')
                && rest[1..]
                    .chars()
                    .next()
                    .map(|c| c.is_ascii_alphabetic())
                    .unwrap_or(false)
            {
                self.pos += 1;
                let Some(token) = self.read_start_tag() else {
                    return None;
                };
                if let Token::StartTag(ref tag) = token {
                    self.after_start_tag(tag);
                }
                return Some(token);
            }

            // Text run. A stray '<' that does not start markup is included.
            let start = self.pos;
            loop {
                let Some(rel) = self.rest().find('<') else {
                    self.pos = self.src().len();
                    break;
                };
                if rel > 0 {
                    self.pos += rel;
                }
                if self.pos == start {
                    self.pos += 1;
                    continue;
                }
                if Self::starts_markup(self.rest()) {
                    break;
                }
                self.pos += 1;
            }
            let text = decode_char_refs(&self.src()[start..self.pos], false);
            if text.is_empty() {
                continue;
            }
            return Some(Token::Text(text));
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal DOM
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, Option<String>)>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

impl Drop for Node {
    fn drop(&mut self) {
        // Deeply nested trees must drop iteratively, otherwise 50k nested
        // elements overflow the stack in the derived recursive drop glue.
        if let Node::Element(el) = self {
            let children = std::mem::replace(&mut el.children, Vec::new());
            if children.is_empty() {
                return;
            }
            let mut pending = children;
            while let Some(mut node) = pending.pop() {
                if let Node::Element(child) = &mut node {
                    let grandchildren = std::mem::replace(&mut child.children, Vec::new());
                    pending.extend(grandchildren);
                }
                // `node` drops here with empty children.
            }
        }
    }
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .and_then(|(_, v)| v.as_deref())
    }

    pub fn text_content(&self) -> String {
        let mut out = String::new();
        let mut stack: Vec<&Node> = self.children.iter().rev().collect();
        while let Some(node) = stack.pop() {
            match node {
                Node::Text(t) => out.push_str(t),
                Node::Element(e) => stack.extend(e.children.iter().rev()),
            }
        }
        out
    }

    pub fn find(&self, tag: &str) -> Option<&Element> {
        let mut stack: Vec<&Element> = self
            .children
            .iter()
            .rev()
            .filter_map(|n| match n {
                Node::Element(e) => Some(e),
                Node::Text(_) => None,
            })
            .collect();
        while let Some(e) = stack.pop() {
            if e.name.eq_ignore_ascii_case(tag) {
                return Some(e);
            }
            stack.extend(e.children.iter().rev().filter_map(|n| match n {
                Node::Element(c) => Some(c),
                Node::Text(_) => None,
            }));
        }
        None
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }
}



const FORMATTING_ELEMENTS: &[&str] = &[
    "a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt",
    "u",
];

const DEFAULT_SCOPE: &[&str] = &[
    "applet", "caption", "html", "marquee", "math", "object", "svg", "table", "td", "th",
    "template", "foreignobject", "desc", "title", "mi", "mo", "mn", "ms", "mtext",
    "annotation-xml",
];
const BUTTON_SCOPE: &[&str] = &[
    "applet", "button", "caption", "html", "marquee", "math", "object", "svg", "table", "td",
    "th", "template", "foreignobject", "desc", "title",
];
const LIST_ITEM_SCOPE: &[&str] = &[
    "applet", "caption", "html", "marquee", "math", "menu", "object", "ol", "svg", "table", "td",
    "th", "template", "ul", "foreignobject", "desc", "title",
];
const TABLE_SCOPE: &[&str] = &["html", "table", "template"];
const IMPLIED_END_TAGS: &[&str] = &[
    "dd", "dt", "li", "optgroup", "option", "p", "rb", "rp", "rt", "rtc",
];

const HTML_SPECIAL: &[&str] = &[
    "address", "applet", "area", "article", "aside", "base", "basefont", "bgsound", "blockquote",
    "body", "br", "button", "caption", "center", "col", "colgroup", "command", "dd", "details",
    "dir", "div", "dl", "dt", "embed", "fieldset", "figcaption", "figure", "footer", "form",
    "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hgroup", "hr",
    "html", "iframe", "image", "img", "input", "isindex", "li", "link", "listing", "main",
    "marquee", "menu", "meta", "nav", "noembed", "noframes", "noscript", "object", "ol", "p",
    "param", "plaintext", "pre", "script", "search", "section", "select", "source", "style",
    "summary", "table", "tbody", "td", "template", "textarea", "tfoot", "th", "thead", "title",
    "tr", "track", "ul", "wbr", "xmp",
];

const BLOCK_START_TAGS: &[&str] = &[
    "address", "article", "aside", "blockquote", "center", "details", "dialog", "dir", "div",
    "dl", "fieldset", "figcaption", "figure", "footer", "header", "hgroup", "main", "menu",
    "nav", "ol", "p", "search", "section", "summary", "ul",
];

const BLOCK_END_TAGS: &[&str] = &[
    "address", "article", "aside", "blockquote", "button", "center", "details", "dialog", "dir",
    "div", "dl", "fieldset", "figcaption", "figure", "footer", "header", "hgroup", "listing",
    "main", "menu", "nav", "ol", "pre", "search", "section", "summary", "ul",
];

const HEADING_TAGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];

fn name_in(name: &str, list: &[&str]) -> bool {
    list.iter().any(|n| name.eq_ignore_ascii_case(n))
}

fn name_eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn is_html_ws_str(text: &str) -> bool {
    is_ascii_ws_str(text)
}

fn adjust_svg_tag_name(name: &str) -> String {
    match name.to_ascii_lowercase().as_str() {
        "altglyph" => "altGlyph",
        "altglyphdef" => "altGlyphDef",
        "altglyphitem" => "altGlyphItem",
        "animatecolor" => "animateColor",
        "animatemotion" => "animateMotion",
        "animatetransform" => "animateTransform",
        "clippath" => "clipPath",
        "feblend" => "feBlend",
        "fecolormatrix" => "feColorMatrix",
        "fecomponenttransfer" => "feComponentTransfer",
        "fecomposite" => "feComposite",
        "feconvolvematrix" => "feConvolveMatrix",
        "fediffuselighting" => "feDiffuseLighting",
        "fedisplacementmap" => "feDisplacementMap",
        "fedistantlight" => "feDistantLight",
        "fedropshadow" => "feDropShadow",
        "feflood" => "feFlood",
        "fefunca" => "feFuncA",
        "fefuncb" => "feFuncB",
        "fefuncg" => "feFuncG",
        "fefuncr" => "feFuncR",
        "fegaussianblur" => "feGaussianBlur",
        "feimage" => "feImage",
        "femerge" => "feMerge",
        "femergenode" => "feMergeNode",
        "femorphology" => "feMorphology",
        "feoffset" => "feOffset",
        "fepointlight" => "fePointLight",
        "fespecularlighting" => "feSpecularLighting",
        "fespotlight" => "feSpotLight",
        "fetile" => "feTile",
        "feturbulence" => "feTurbulence",
        "foreignobject" => "foreignObject",
        "glyphref" => "glyphRef",
        "lineargradient" => "linearGradient",
        "radialgradient" => "radialGradient",
        "textpath" => "textPath",
        _ => name,
    }
    .to_string()
}

fn adjust_svg_attrs(attrs: Vec<(String, Option<String>)>) -> Vec<(String, Option<String>)> {
    attrs
        .into_iter()
        .map(|(key, value)| {
            let adjusted = match key.to_ascii_lowercase().as_str() {
                "attributename" => "attributeName",
                "attributetype" => "attributeType",
                "basefrequency" => "baseFrequency",
                "baseprofile" => "baseProfile",
                "calcmode" => "calcMode",
                "clippathunits" => "clipPathUnits",
                "diffuseconstant" => "diffuseConstant",
                "edgemode" => "edgeMode",
                "filterunits" => "filterUnits",
                "glyphref" => "glyphRef",
                "gradienttransform" => "gradientTransform",
                "gradientunits" => "gradientUnits",
                "kernelmatrix" => "kernelMatrix",
                "kernelunitlength" => "kernelUnitLength",
                "keypoints" => "keyPoints",
                "keysplines" => "keySplines",
                "keytimes" => "keyTimes",
                "lengthadjust" => "lengthAdjust",
                "limitingconeangle" => "limitingConeAngle",
                "markerheight" => "markerHeight",
                "markerunits" => "markerUnits",
                "markerwidth" => "markerWidth",
                "maskcontentunits" => "maskContentUnits",
                "maskunits" => "maskUnits",
                "numoctaves" => "numOctaves",
                "pathlength" => "pathLength",
                "patterncontentunits" => "patternContentUnits",
                "patterntransform" => "patternTransform",
                "patternunits" => "patternUnits",
                "pointsatx" => "pointsAtX",
                "pointsaty" => "pointsAtY",
                "pointsatz" => "pointsAtZ",
                "preservealpha" => "preserveAlpha",
                "preserveaspectratio" => "preserveAspectRatio",
                "primitiveunits" => "primitiveUnits",
                "refx" => "refX",
                "refy" => "refY",
                "repeatcount" => "repeatCount",
                "repeatdur" => "repeatDur",
                "requiredextensions" => "requiredExtensions",
                "requiredfeatures" => "requiredFeatures",
                "specularconstant" => "specularConstant",
                "specularexponent" => "specularExponent",
                "spreadmethod" => "spreadMethod",
                "startoffset" => "startOffset",
                "stddeviation" => "stdDeviation",
                "stitchtiles" => "stitchTiles",
                "surfacescale" => "surfaceScale",
                "systemlanguage" => "systemLanguage",
                "tablevalues" => "tableValues",
                "targetx" => "targetX",
                "targety" => "targetY",
                "textlength" => "textLength",
                "viewbox" => "viewBox",
                "viewtarget" => "viewTarget",
                "xchannelselector" => "xChannelSelector",
                "ychannelselector" => "yChannelSelector",
                "zoomandpan" => "zoomAndPan",
                _ => key.as_str(),
            };
            (adjusted.to_string(), value)
        })
        .collect()
}

fn adjust_mathml_attrs(attrs: Vec<(String, Option<String>)>) -> Vec<(String, Option<String>)> {
    attrs
        .into_iter()
        .map(|(key, value)| {
            let adjusted = if key.eq_ignore_ascii_case("definitionurl") {
                "definitionURL".to_string()
            } else {
                key
            };
            (adjusted, value)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Arena DOM used during tree construction
// ---------------------------------------------------------------------------

enum ANode {
    Document {
        children: Vec<usize>,
    },
    Element {
        name: String,
        attrs: Vec<(String, Option<String>)>,
        ns: Ns,
        children: Vec<usize>,
    },
    Text(String),
}

struct Arena {
    nodes: Vec<ANode>,
    parent: Vec<Option<usize>>,
}

impl Arena {
    fn new() -> Self {
        Self {
            nodes: vec![ANode::Document {
                children: Vec::new(),
            }],
            parent: vec![None],
        }
    }

    fn create_element(&mut self, name: String, attrs: Vec<(String, Option<String>)>, ns: Ns) -> usize {
        let id = self.nodes.len();
        self.nodes.push(ANode::Element {
            name,
            attrs,
            ns,
            children: Vec::new(),
        });
        self.parent.push(None);
        id
    }

    fn create_text(&mut self, text: String) -> usize {
        let id = self.nodes.len();
        self.nodes.push(ANode::Text(text));
        self.parent.push(None);
        id
    }

    fn name(&self, id: usize) -> &str {
        match &self.nodes[id] {
            ANode::Element { name, .. } => name.as_str(),
            ANode::Document { .. } => "#document",
            ANode::Text(_) => "",
        }
    }

    fn ns(&self, id: usize) -> Ns {
        match &self.nodes[id] {
            ANode::Element { ns, .. } => *ns,
            _ => Ns::Html,
        }
    }

    fn attrs(&self, id: usize) -> &[(String, Option<String>)] {
        match &self.nodes[id] {
            ANode::Element { attrs, .. } => attrs.as_slice(),
            _ => &[],
        }
    }

    fn children(&self, id: usize) -> &[usize] {
        match &self.nodes[id] {
            ANode::Document { children } | ANode::Element { children, .. } => children.as_slice(),
            ANode::Text(_) => &[],
        }
    }

    fn children_mut(&mut self, id: usize) -> &mut Vec<usize> {
        match &mut self.nodes[id] {
            ANode::Document { children } | ANode::Element { children, .. } => children,
            ANode::Text(_) => panic!("text node has no children"),
        }
    }

    fn is_element(&self, id: usize) -> bool {
        matches!(self.nodes[id], ANode::Element { .. })
    }

    fn set_parent(&mut self, child: usize, parent: usize) {
        self.parent[child] = Some(parent);
    }

    fn detach(&mut self, child: usize) {
        let Some(p) = self.parent[child].take() else {
            return;
        };
        if let Some(pos) = self.children(p).iter().position(|&x| x == child) {
            self.children_mut(p).remove(pos);
        }
    }

    fn append_child(&mut self, parent: usize, child: usize) {
        self.detach(child);
        self.children_mut(parent).push(child);
        self.parent[child] = Some(parent);
    }

    fn insert_child_at(&mut self, parent: usize, index: usize, child: usize) {
        self.detach(child);
        let len = self.children(parent).len();
        let idx = index.min(len);
        self.children_mut(parent).insert(idx, child);
        self.parent[child] = Some(parent);
    }

    fn insert_text_at(&mut self, parent: usize, index: usize, text: &str) {
        if text.is_empty() {
            return;
        }
        let len = self.children(parent).len();
        let idx = index.min(len);
        if idx > 0 {
            let prev = self.children(parent)[idx - 1];
            if let ANode::Text(existing) = &mut self.nodes[prev] {
                existing.push_str(text);
                return;
            }
        }
        let id = self.create_text(text.to_string());
        self.insert_child_at(parent, idx, id);
    }

    fn clone_shallow(&mut self, id: usize) -> usize {
        let (name, attrs, ns) = match &self.nodes[id] {
            ANode::Element { name, attrs, ns, .. } => (name.clone(), attrs.clone(), *ns),
            _ => return 0,
        };
        self.create_element(name, attrs, ns)
    }
}

// ---------------------------------------------------------------------------
// Tree builder
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum ActiveEntry {
    Marker,
    Element(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Text,
    Body,
    InTable,
    InTableBody,
    InRow,
    InCell,
    InCaption,
    InColumnGroup,
    InSelect,
}

struct TreeBuilder {
    arena: Arena,
    stack: Vec<usize>,
    stack_modes: Vec<Mode>,
    open_counts: std::collections::HashMap<String, usize>,
    open_pos: std::collections::HashMap<usize, usize>,
    active: Vec<ActiveEntry>,
    form_pointer: Option<usize>,
}

impl TreeBuilder {
    fn new() -> Self {
        Self {
            arena: Arena::new(),
            stack: Vec::new(),
            stack_modes: Vec::new(),
            open_counts: std::collections::HashMap::new(),
            open_pos: std::collections::HashMap::new(),
            active: Vec::new(),
            form_pointer: None,
        }
    }

    fn top(&self) -> Option<usize> {
        self.stack.last().copied()
    }

    fn top_is(&self, name: &str) -> bool {
        self.top()
            .map_or(false, |id| self.arena.is_element(id) && name_eq(self.arena.name(id), name))
    }

    fn stack_mode_for(&self, id: usize, inherited: Mode) -> Mode {
        if self.arena.ns(id) != Ns::Html {
            return inherited;
        }
        let name = self.arena.name(id).to_ascii_lowercase();
        match name.as_str() {
            "table" => Mode::InTable,
            "caption" => Mode::InCaption,
            "colgroup" => Mode::InColumnGroup,
            "tbody" | "tfoot" | "thead" => Mode::InTableBody,
            "tr" => Mode::InRow,
            "td" | "th" => Mode::InCell,
            "select" => Mode::InSelect,
            "template" => Mode::Body,
            "title" | "textarea" | "script" | "style" | "xmp" | "iframe" | "noembed"
            | "noframes" | "plaintext" => Mode::Text,
            _ => inherited,
        }
    }

    fn open_push(&mut self, id: usize) {
        let name = self.arena.name(id).to_ascii_lowercase();
        let inherited = self.stack_modes.last().copied().unwrap_or(Mode::Body);
        let mode = self.stack_mode_for(id, inherited);
        let pos = self.stack.len();
        self.stack.push(id);
        self.stack_modes.push(mode);
        self.open_pos.insert(id, pos);
        *self.open_counts.entry(name).or_insert(0) += 1;
    }

    fn open_pop(&mut self) -> Option<usize> {
        let id = self.stack.pop()?;
        self.stack_modes.pop();
        self.open_pos.remove(&id);
        let name = self.arena.name(id).to_ascii_lowercase();
        if let Some(count) = self.open_counts.get_mut(&name) {
            *count -= 1;
            if *count == 0 {
                self.open_counts.remove(&name);
            }
        }
        Some(id)
    }

    fn open_truncate(&mut self, len: usize) {
        if len >= self.stack.len() {
            return;
        }
        let removed: Vec<usize> = self.stack[len..].to_vec();
        self.stack.truncate(len);
        self.stack_modes.truncate(len);
        for id in removed {
            self.open_pos.remove(&id);
            let name = self.arena.name(id).to_ascii_lowercase();
            if let Some(count) = self.open_counts.get_mut(&name) {
                *count -= 1;
                if *count == 0 {
                    self.open_counts.remove(&name);
                }
            }
        }
    }

    fn open_remove(&mut self, index: usize) -> usize {
        let id = self.stack.remove(index);
        self.stack_modes.remove(index);
        self.open_pos.remove(&id);
        let name = self.arena.name(id).to_ascii_lowercase();
        if let Some(count) = self.open_counts.get_mut(&name) {
            *count -= 1;
            if *count == 0 {
                self.open_counts.remove(&name);
            }
        }
        for pos in index..self.stack.len() {
            self.open_pos.insert(self.stack[pos], pos);
        }
        id
    }

    fn open_insert(&mut self, index: usize, id: usize) {
        let index = index.min(self.stack.len());
        let name = self.arena.name(id).to_ascii_lowercase();
        let inherited = if index > 0 {
            self.stack_modes[index - 1]
        } else {
            self.stack_modes.last().copied().unwrap_or(Mode::Body)
        };
        let mode = self.stack_mode_for(id, inherited);
        self.stack.insert(index, id);
        self.stack_modes.insert(index, mode);
        *self.open_counts.entry(name).or_insert(0) += 1;
        for pos in index..self.stack.len() {
            self.open_pos.insert(self.stack[pos], pos);
        }
    }

    fn open_clear(&mut self) {
        self.stack.clear();
        self.stack_modes.clear();
        self.open_counts.clear();
        self.open_pos.clear();
    }

    fn open_count(&self, name: &str) -> usize {
        self.open_counts
            .get(&name.to_ascii_lowercase())
            .copied()
            .unwrap_or(0)
    }

    fn stack_position(&self, id: usize) -> Option<usize> {
        self.open_pos.get(&id).copied()
    }


    fn is_name(&self, id: usize, name: &str) -> bool {
        self.arena.is_element(id) && name_eq(self.arena.name(id), name)
    }

    fn is_html_table_context(&self, id: usize) -> bool {
        self.arena.ns(id) == Ns::Html
            && matches!(
                self.arena.name(id).to_ascii_lowercase().as_str(),
                "table" | "tbody" | "tfoot" | "thead" | "tr"
            )
    }

    fn is_mathml_text_integration_point(&self, id: usize) -> bool {
        self.arena.ns(id) == Ns::Math
            && matches!(
                self.arena.name(id).to_ascii_lowercase().as_str(),
                "mi" | "mo" | "mn" | "ms" | "mtext"
            )
    }

    fn is_html_integration_point(&self, id: usize) -> bool {
        match self.arena.ns(id) {
            Ns::Svg => matches!(
                self.arena.name(id).to_ascii_lowercase().as_str(),
                "foreignobject" | "desc" | "title"
            ),
            Ns::Math => {
                if name_eq(self.arena.name(id), "annotation-xml") {
                    self.arena
                        .attrs(id)
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case("encoding"))
                        .and_then(|(_, v)| v.as_deref())
                        .map_or(false, |v| {
                            v.eq_ignore_ascii_case("text/html")
                                || v.eq_ignore_ascii_case("application/xhtml+xml")
                        })
                } else {
                    false
                }
            }
            Ns::Html => false,
        }
    }

    fn is_special(&self, id: usize) -> bool {
        match self.arena.ns(id) {
            Ns::Html => name_in(self.arena.name(id), HTML_SPECIAL),
            Ns::Math => matches!(
                self.arena.name(id).to_ascii_lowercase().as_str(),
                "mi" | "mo" | "mn" | "ms" | "mtext" | "annotation-xml"
            ),
            Ns::Svg => matches!(
                self.arena.name(id).to_ascii_lowercase().as_str(),
                "foreignobject" | "desc" | "title"
            ),
        }
    }

    fn has_in_scope_pos(&self, targets: &[&str], boundaries: &[&str]) -> Option<usize> {
        if !targets.iter().any(|t| self.open_count(t) > 0) {
            return None;
        }
        for idx in (0..self.stack.len()).rev() {
            let id = self.stack[idx];
            let name = self.arena.name(id);
            if name_in(name, targets) {
                return Some(idx);
            }
            if name_in(name, boundaries) {
                return None;
            }
        }
        None
    }

    fn has_in_scope(&self, target: &str, boundaries: &[&str]) -> bool {
        self.has_in_scope_pos(&[target], boundaries).is_some()
    }

    fn appropriate_place(&self, foster: bool) -> (usize, usize) {
        let current = self.top().unwrap_or(0);
        if foster && current != 0 && self.is_html_table_context(current) {
            return self.foster_place();
        }
        (current, self.arena.children(current).len())
    }

    fn foster_place(&self) -> (usize, usize) {
        let last_template = self.stack.iter().rposition(|&id| {
            self.arena.ns(id) == Ns::Html && self.is_name(id, "template")
        });
        let last_table = self.stack.iter().rposition(|&id| {
            self.arena.ns(id) == Ns::Html && self.is_name(id, "table")
        });
        if let Some(ti) = last_template {
            if last_table.map_or(true, |tb| ti > tb) {
                let tid = self.stack[ti];
                return (tid, self.arena.children(tid).len());
            }
        }
        if let Some(tbi) = last_table {
            let table_id = self.stack[tbi];
            if let Some(parent) = self.arena.parent[table_id] {
                let idx = self
                    .arena
                    .children(parent)
                    .iter()
                    .position(|&x| x == table_id)
                    .unwrap_or_else(|| self.arena.children(parent).len());
                return (parent, idx);
            }
            let p = if tbi > 0 { self.stack[tbi - 1] } else { 0 };
            return (p, self.arena.children(p).len());
        }
        let p = self.stack.first().copied().unwrap_or(0);
        (p, self.arena.children(p).len())
    }

    fn adopt_insert_place(&self, common_ancestor: usize) -> (usize, usize) {
        if common_ancestor != 0 && self.is_html_table_context(common_ancestor) {
            self.foster_place()
        } else {
            (
                common_ancestor,
                self.arena.children(common_ancestor).len(),
            )
        }
    }

    fn insert_node_at_place(&mut self, id: usize, foster: bool) {
        let (parent, idx) = self.appropriate_place(foster);
        self.arena.insert_child_at(parent, idx, id);
    }

    fn insert_element(
        &mut self,
        name: &str,
        attrs: Vec<(String, Option<String>)>,
        ns: Ns,
        foster: bool,
    ) -> usize {
        let id = self.arena.create_element(name.to_string(), attrs, ns);
        self.insert_node_at_place(id, foster);
        id
    }

    fn insert_push(
        &mut self,
        name: &str,
        attrs: Vec<(String, Option<String>)>,
        ns: Ns,
        foster: bool,
    ) -> usize {
        let id = self.insert_element(name, attrs, ns, foster);
        self.open_push(id);
        id
    }

    fn insert_void(
        &mut self,
        name: &str,
        attrs: Vec<(String, Option<String>)>,
        ns: Ns,
        foster: bool,
    ) -> usize {
        self.insert_element(name, attrs, ns, foster)
    }

    fn insert_text(&mut self, text: &str, foster: bool) {
        if text.is_empty() {
            return;
        }
        let (parent, idx) = self.appropriate_place(foster);
        self.arena.insert_text_at(parent, idx, text);
    }

    fn append_text_current(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let parent = self.top().unwrap_or(0);
        let idx = self.arena.children(parent).len();
        self.arena.insert_text_at(parent, idx, text);
    }

    fn merge_attrs_into(&mut self, id: usize, attrs: &[(String, Option<String>)]) {
        let mut merged = self.arena.attrs(id).to_vec();
        for (key, value) in attrs {
            if !merged.iter().any(|(k, _)| k.eq_ignore_ascii_case(key)) {
                merged.push((key.clone(), value.clone()));
            }
        }
        if let ANode::Element { attrs: slot, .. } = &mut self.arena.nodes[id] {
            *slot = merged;
        }
    }

    fn find_html_element(&self) -> Option<usize> {
        if let Some(&id) = self
            .stack
            .iter()
            .rev()
            .find(|&&id| self.arena.ns(id) == Ns::Html && self.is_name(id, "html"))
        {
            return Some(id);
        }
        self.arena
            .children(0)
            .iter()
            .copied()
            .find(|&id| self.arena.is_element(id) && self.is_name(id, "html"))
    }

    fn find_body_element(&self) -> Option<usize> {
        if let Some(&id) = self
            .stack
            .iter()
            .rev()
            .find(|&&id| self.arena.ns(id) == Ns::Html && self.is_name(id, "body"))
        {
            return Some(id);
        }
        self.arena
            .children(0)
            .iter()
            .copied()
            .find(|&id| self.arena.is_element(id) && self.is_name(id, "body"))
    }

    // ---- active formatting elements -------------------------------------

    fn active_identity(&self, id: usize) -> (String, Vec<(String, Option<String>)>, Ns) {
        (
            self.arena.name(id).to_string(),
            self.arena.attrs(id).to_vec(),
            self.arena.ns(id),
        )
    }

    fn push_active(&mut self, id: usize) {
        let (name, attrs, ns) = self.active_identity(id);
        // Noah's Ark: at most three identical formatting elements since marker.
        let mut matches: Vec<usize> = Vec::new();
        let scan_limit = self.active.len().saturating_sub(128);
        for idx in (0..self.active.len()).rev() {
            if idx < scan_limit {
                break;
            }
            match self.active[idx] {
                ActiveEntry::Marker => break,
                ActiveEntry::Element(eid) => {
                    if self.arena.name(eid) == name
                        && self.arena.attrs(eid) == attrs.as_slice()
                        && self.arena.ns(eid) == ns
                    {
                        matches.push(idx);
                        if matches.len() >= 3 {
                            let earliest = *matches.last().unwrap();
                            self.active.remove(earliest);
                            break;
                        }
                    }
                }
            }
        }
        self.active.push(ActiveEntry::Element(id));
    }

    fn active_formatting_after_marker(&self, name: &str) -> Option<(usize, usize)> {
        for idx in (0..self.active.len()).rev() {
            match self.active[idx] {
                ActiveEntry::Marker => break,
                ActiveEntry::Element(id) => {
                    if self.arena.name(id).eq_ignore_ascii_case(name) {
                        return Some((idx, id));
                    }
                }
            }
        }
        None
    }

    fn insert_marker(&mut self) {
        self.active.push(ActiveEntry::Marker);
    }

    fn clear_active_to_marker(&mut self) {
        while let Some(entry) = self.active.pop() {
            if matches!(entry, ActiveEntry::Marker) {
                break;
            }
        }
    }

    fn remove_active_element(&mut self, id: usize) {
        if let Some(pos) = self
            .active
            .iter()
            .rposition(|e| matches!(e, ActiveEntry::Element(x) if *x == id))
        {
            self.active.remove(pos);
        }
    }

    fn in_stack(&self, id: usize) -> bool {
        self.open_pos.contains_key(&id)
    }

    fn reconstruct_formatting(&mut self, foster: bool) {
        if self.active.is_empty() || matches!(self.active.last(), Some(ActiveEntry::Marker)) {
            return;
        }
        let mut start = self.active.len();
        while start > 0 {
            start -= 1;
            match self.active[start] {
                ActiveEntry::Marker => {
                    start += 1;
                    break;
                }
                ActiveEntry::Element(id) => {
                    if self.in_stack(id) {
                        start += 1;
                        break;
                    }
                }
            }
        }
        for j in start..self.active.len() {
            let old_id = match self.active[j] {
                ActiveEntry::Element(id) => id,
                ActiveEntry::Marker => continue,
            };
            let clone = self.arena.clone_shallow(old_id);
            self.insert_node_at_place(clone, foster);
            self.open_push(clone);
            self.active[j] = ActiveEntry::Element(clone);
        }
    }

    fn generate_implied_end_tags(&mut self, exclude: Option<&str>) {
        while let Some(id) = self.top() {
            let name = self.arena.name(id);
            if !name_in(name, IMPLIED_END_TAGS) {
                break;
            }
            if exclude.map_or(false, |ex| name_eq(name, ex)) {
                break;
            }
            self.open_pop();
        }
    }

    fn close_p_in_button_scope(&mut self) {
        if let Some(pos) = self.has_in_scope_pos(&["p"], BUTTON_SCOPE) {
            let p_id = self.stack[pos];
            self.generate_implied_end_tags(Some("p"));
            if let Some(pos2) = self.stack.iter().rposition(|&x| x == p_id) {
                self.open_truncate(pos2);
            }
        }
    }

    fn close_in_scope(&mut self, name: &str, boundaries: &[&str], exclude: Option<&str>) {
        if let Some(pos) = self.has_in_scope_pos(&[name], boundaries) {
            let id = self.stack[pos];
            self.generate_implied_end_tags(exclude);
            if let Some(pos2) = self.stack.iter().rposition(|&x| x == id) {
                self.open_truncate(pos2);
            }
        }
    }

    fn close_list_item_like(&mut self, targets: &[&str]) {
        let mut idx = self.stack.len();
        while idx > 0 {
            idx -= 1;
            let id = self.stack[idx];
            let nm = self.arena.name(id).to_string();
            if targets.iter().any(|t| name_eq(&nm, t)) {
                self.generate_implied_end_tags(Some(&nm));
                if let Some(pos) = self.stack.iter().rposition(|&x| x == id) {
                    self.open_truncate(pos);
                }
                return;
            }
            if self.is_special(id) && !matches!(nm.as_str(), "address" | "div" | "p") {
                return;
            }
        }
    }

    fn clear_to_table_context(&mut self) {
        while let Some(id) = self.top() {
            let name = self.arena.name(id);
            if name_in(name, &["table", "template", "html"]) {
                break;
            }
            self.open_pop();
        }
    }

    fn clear_to_table_body_context(&mut self) {
        while let Some(id) = self.top() {
            let name = self.arena.name(id);
            if name_in(name, &["tbody", "tfoot", "thead", "template", "html"]) {
                break;
            }
            self.open_pop();
        }
    }

    fn clear_to_row_context(&mut self) {
        while let Some(id) = self.top() {
            let name = self.arena.name(id);
            if name_in(name, &["tr", "template", "html"]) {
                break;
            }
            self.open_pop();
        }
    }

    fn close_cell(&mut self) {
        self.generate_implied_end_tags(None);
        loop {
            let Some(id) = self.open_pop() else {
                break;
            };
            if name_in(self.arena.name(id), &["td", "th"]) {
                break;
            }
        }
        self.clear_active_to_marker();
    }

    fn close_caption(&mut self) {
        self.generate_implied_end_tags(None);
        loop {
            let Some(id) = self.open_pop() else {
                break;
            };
            if self.is_name(id, "caption") {
                break;
            }
        }
        self.clear_active_to_marker();
    }

    fn close_template(&mut self) {
        if let Some(pos) = self.has_in_scope_pos(&["template"], DEFAULT_SCOPE) {
            let id = self.stack[pos];
            self.generate_implied_end_tags(None);
            if let Some(pos2) = self.stack.iter().rposition(|&x| x == id) {
                self.open_truncate(pos2);
            }
            self.clear_active_to_marker();
        }
    }

    fn close_select(&mut self) -> bool {
        if let Some(pos) = self
            .stack
            .iter()
            .rposition(|&id| self.arena.ns(id) == Ns::Html && self.is_name(id, "select"))
        {
            self.open_truncate(pos);
            true
        } else {
            false
        }
    }

    fn select_has_table_ancestor(&self) -> bool {
        let Some(sel_pos) = self.stack.iter().rposition(|&id| {
            self.arena.ns(id) == Ns::Html && self.is_name(id, "select")
        }) else {
            return false;
        };
        for &id in self.stack[..sel_pos].iter().rev() {
            if self.arena.ns(id) != Ns::Html {
                continue;
            }
            let name = self.arena.name(id);
            if name_eq(name, "template") {
                return false;
            }
            if name_in(
                name,
                &[
                    "table", "caption", "colgroup", "tbody", "tfoot", "thead", "tr", "td", "th",
                ],
            ) {
                return true;
            }
        }
        false
    }

    // ---- adoption agency (basic, HTML5 algorithm) ------------------------

    fn adoption_agency(&mut self, subject: &str) {
        for _ in 0..8 {
            let Some((fmt_ai, fmt_id)) = self.active_formatting_after_marker(subject) else {
                self.end_tag_other(subject);
                return;
            };
            let Some(fpos) = self.stack_position(fmt_id) else {
                self.active.remove(fmt_ai);
                return;
            };
            if !self.has_in_scope(subject, DEFAULT_SCOPE) {
                return;
            }
            let mut furthest_opt = None;
            for &id in &self.stack[fpos + 1..] {
                if self.is_special(id) {
                    furthest_opt = Some(id);
                    break;
                }
            }
            let Some(furthest_id) = furthest_opt else {
                while let Some(id) = self.open_pop() {
                    if id == fmt_id {
                        break;
                    }
                }
                self.remove_active_element(fmt_id);
                return;
            };
            let common_ancestor = if fpos == 0 { 0 } else { self.stack[fpos - 1] };
            let mut bookmark = fmt_ai;
            let mut last_node = furthest_id;
            let mut node_idx = self.stack_position(furthest_id).unwrap();
            let mut inner = 0u32;
            while node_idx > 0 {
                node_idx -= 1;
                let node_id = self.stack[node_idx];
                if node_id == fmt_id {
                    break;
                }
                inner += 1;
                let active_pos = self
                    .active
                    .iter()
                    .rposition(|e| matches!(e, ActiveEntry::Element(id) if *id == node_id));
                if inner > 3 {
                    if let Some(ap) = active_pos {
                        self.active.remove(ap);
                    }
                    self.open_remove(node_idx);
                    continue;
                }
                let Some(ap) = active_pos else {
                    self.open_remove(node_idx);
                    continue;
                };
                let clone_id = self.arena.clone_shallow(node_id);
                self.active[ap] = ActiveEntry::Element(clone_id);
                self.stack[node_idx] = clone_id;
                if last_node == furthest_id {
                    if let Some(cpos) = self.active.iter().rposition(
                        |e| matches!(e, ActiveEntry::Element(id) if *id == clone_id),
                    ) {
                        bookmark = cpos + 1;
                    }
                }
                self.arena.detach(last_node);
                self.arena.append_child(clone_id, last_node);
                last_node = clone_id;
            }
            // Step 10: insert last_node at the appropriate place using
            // common ancestor as override target.
            self.arena.detach(last_node);
            let (p, idx) = self.adopt_insert_place(common_ancestor);
            self.arena.insert_child_at(p, idx, last_node);
            // Steps 11-13: clone formatting element, move children of the
            // furthest block into it, append it to the furthest block.
            let new_fmt = self.arena.clone_shallow(fmt_id);
            let moved = std::mem::take(self.arena.children_mut(furthest_id));
            for &kid in &moved {
                self.arena.set_parent(kid, new_fmt);
            }
            self.arena.children_mut(new_fmt).extend(moved);
            self.arena.append_child(furthest_id, new_fmt);
            // Step 14: replace formatting element in active list.
            if let Some(pos) = self
                .active
                .iter()
                .position(|e| matches!(e, ActiveEntry::Element(id) if *id == fmt_id))
            {
                self.active.remove(pos);
                let ins = bookmark.min(self.active.len());
                self.active.insert(ins, ActiveEntry::Element(new_fmt));
            }
            // Step 15: replace formatting element in stack of open elements.
            if let Some(pos) = self.stack_position(fmt_id) {
                self.open_remove(pos);
            }
            if let Some(pos) = self.stack_position(furthest_id) {
                self.open_insert(pos + 1, new_fmt);
            } else {
                self.open_push(new_fmt);
            }
        }
    }

    // ---- text ------------------------------------------------------------

    fn text(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        let Some(top) = self.top() else {
            self.reconstruct_formatting(false);
            self.append_text_current(&text);
            return;
        };
        let ns = self.arena.ns(top);
        if ns != Ns::Html {
            self.append_text_current(&text);
            return;
        }
        let top_name = self.arena.name(top).to_ascii_lowercase();
        if matches!(
            top_name.as_str(),
            "title"
                | "textarea"
                | "script"
                | "style"
                | "xmp"
                | "iframe"
                | "noembed"
                | "noframes"
                | "plaintext"
        ) {
            let mut payload = text;
            if top_name == "textarea"
                && self.arena.children(top).is_empty()
                && payload.starts_with('\n')
            {
                payload.remove(0);
            }
            if !payload.is_empty() {
                self.append_text_current(&payload);
            }
            return;
        }
        match self.mode() {
            Mode::InTable | Mode::InTableBody | Mode::InRow => {
                if is_html_ws_str(&text) {
                    self.append_text_current(&text);
                } else {
                    self.reconstruct_formatting(true);
                    self.insert_text(&text, true);
                }
            }
            Mode::InColumnGroup => {
                if is_html_ws_str(&text) {
                    self.append_text_current(&text);
                } else {
                    self.open_pop();
                    self.text(text);
                }
            }
            Mode::InSelect => {
                self.append_text_current(&text);
            }
            _ => {
                let mut payload = text;
                if matches!(top_name.as_str(), "pre" | "listing" | "textarea")
                    && self.arena.children(top).is_empty()
                    && payload.starts_with('\n')
                {
                    payload.remove(0);
                }
                if payload.is_empty() {
                    return;
                }
                self.reconstruct_formatting(false);
                self.append_text_current(&payload);
            }
        }
    }

    // ---- insertion modes --------------------------------------------------

    fn mode(&self) -> Mode {
        // Each open element remembers the insertion mode its contents are
        // processed in, so this is O(1) and captures fostered elements,
        // table cells/rows, select, template and raw-text states.
        self.stack_modes.last().copied().unwrap_or(Mode::Body)
    }

    // ---- foreign content --------------------------------------------------

    fn foreign_token_goes_html(&self, top: usize, name: &str) -> bool {
        if self.is_mathml_text_integration_point(top) {
            return !matches!(name, "mglyph" | "malignmark");
        }
        if self.arena.ns(top) == Ns::Math
            && self.is_name(top, "annotation-xml")
            && name_eq(name, "svg")
        {
            return true;
        }
        self.is_html_integration_point(top)
    }

    fn foreign_start_tag(&mut self, tag: Tag) {
        let Some(top) = self.top() else {
            return;
        };
        let ns = self.arena.ns(top);
        let name = if ns == Ns::Svg {
            adjust_svg_tag_name(&tag.name)
        } else {
            tag.name.clone()
        };
        let attrs = if ns == Ns::Svg {
            adjust_svg_attrs(tag.attrs)
        } else {
            adjust_mathml_attrs(tag.attrs)
        };
        let id = self.insert_element(&name, attrs, ns, false);
        if !tag.self_closing {
            self.open_push(id);
        }
    }

    fn start_tag(&mut self, mut tag: Tag) {
        if let Some(top) = self.top() {
            if self.arena.ns(top) != Ns::Html {
                if !self.foreign_token_goes_html(top, &tag.name) {
                    if name_in(&tag.name, BREAKOUT_START_TAGS) {
                        while let Some(cur) = self.top() {
                            if self.arena.ns(cur) == Ns::Html
                                || self.is_html_integration_point(cur)
                                || self.is_mathml_text_integration_point(cur)
                            {
                                break;
                            }
                            self.open_pop();
                        }
                        // Reprocess with HTML rules below.
                    } else {
                        self.foreign_start_tag(tag);
                        return;
                    }
                }
            }
        }
        // HTML rules.
        if tag.name == "image" {
            tag.name = "img".to_string();
        }
        match self.mode() {
            Mode::Text => {
                // Raw/RCDATA tokens normally only produce end tags here.
                self.body_start_tag(tag, false);
            }
            Mode::InTable => self.in_table_start(tag),
            Mode::InTableBody => self.in_table_body_start(tag),
            Mode::InRow => self.in_row_start(tag),
            Mode::InCell => self.in_cell_start(tag),
            Mode::InCaption => self.in_caption_start(tag),
            Mode::InColumnGroup => self.in_column_group_start(tag),
            Mode::InSelect => self.in_select_start(tag),
            Mode::Body => self.body_start_tag(tag, false),
        }
    }

    fn body_start_tag(&mut self, tag: Tag, foster: bool) {
        let name = tag.name.as_str();
        let attrs = tag.attrs;
        let self_closing = tag.self_closing;
        match name {
            "html" => {
                if let Some(id) = self.find_html_element() {
                    self.merge_attrs_into(id, &attrs);
                } else {
                    self.insert_push("html", attrs, Ns::Html, foster);
                }
            }
            "body" => {
                if let Some(id) = self.find_body_element() {
                    self.merge_attrs_into(id, &attrs);
                } else {
                    self.insert_push("body", attrs, Ns::Html, foster);
                }
            }
            "head" => {
                self.insert_push("head", attrs, Ns::Html, foster);
            }
            "frameset" | "frame" => {}
            n if BLOCK_START_TAGS.contains(&n) => {
                self.close_p_in_button_scope();
                self.insert_push(n, attrs, Ns::Html, foster);
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.close_p_in_button_scope();
                if let Some(top) = self.top() {
                    if name_in(self.arena.name(top), HEADING_TAGS) {
                        self.open_pop();
                    }
                }
                self.insert_push(name, attrs, Ns::Html, foster);
            }
            "pre" | "listing" => {
                self.close_p_in_button_scope();
                self.insert_push(name, attrs, Ns::Html, foster);
            }
            "form" => {
                if self.form_pointer.is_none()
                    && !self
                        .stack
                        .iter()
                        .any(|&id| self.arena.ns(id) == Ns::Html && self.is_name(id, "template"))
                {
                    self.close_p_in_button_scope();
                    let id = self.insert_push("form", attrs, Ns::Html, foster);
                    self.form_pointer = Some(id);
                }
            }
            "li" => {
                self.close_list_item_like(&["li"]);
                self.close_p_in_button_scope();
                self.insert_push("li", attrs, Ns::Html, foster);
            }
            "dd" | "dt" => {
                self.close_list_item_like(&["dd", "dt"]);
                self.close_p_in_button_scope();
                self.insert_push(name, attrs, Ns::Html, foster);
            }
            "plaintext" => {
                self.close_p_in_button_scope();
                self.insert_push("plaintext", attrs, Ns::Html, foster);
            }
            "button" => {
                if self.has_in_scope("button", DEFAULT_SCOPE) {
                    let id = self.has_in_scope_pos(&["button"], DEFAULT_SCOPE).map(|p| self.stack[p]);
                    self.generate_implied_end_tags(None);
                    if let Some(id) = id {
                        if let Some(pos) = self.stack.iter().rposition(|&x| x == id) {
                            self.open_truncate(pos);
                        }
                    }
                }
                self.reconstruct_formatting(foster);
                self.insert_push("button", attrs, Ns::Html, foster);
            }
            "a" => {
                if let Some((_, old_id)) = self.active_formatting_after_marker("a") {
                    self.adoption_agency("a");
                    self.remove_active_element(old_id);
                }
                self.reconstruct_formatting(foster);
                let id = self.insert_push("a", attrs, Ns::Html, foster);
                self.push_active(id);
            }
            "b" | "big" | "code" | "em" | "font" | "i" | "s" | "small" | "strike" | "strong"
            | "tt" | "u" => {
                self.reconstruct_formatting(foster);
                let id = self.insert_push(name, attrs, Ns::Html, foster);
                self.push_active(id);
            }
            "nobr" => {
                self.reconstruct_formatting(foster);
                if self.has_in_scope("nobr", DEFAULT_SCOPE) {
                    self.adoption_agency("nobr");
                    self.reconstruct_formatting(foster);
                }
                let id = self.insert_push("nobr", attrs, Ns::Html, foster);
                self.push_active(id);
            }
            "applet" | "marquee" | "object" => {
                self.reconstruct_formatting(foster);
                self.insert_push(name, attrs, Ns::Html, foster);
                self.insert_marker();
            }
            "table" => {
                self.close_p_in_button_scope();
                self.insert_push("table", attrs, Ns::Html, foster);
            }
            "area" | "br" | "embed" | "img" | "keygen" | "wbr" => {
                self.reconstruct_formatting(foster);
                self.insert_void(name, attrs, Ns::Html, foster);
            }
            "input" => {
                self.reconstruct_formatting(foster);
                self.insert_void("input", attrs, Ns::Html, foster);
            }
            "param" | "source" | "track" => {
                self.insert_void(name, attrs, Ns::Html, foster);
            }
            "hr" => {
                self.close_p_in_button_scope();
                self.insert_void("hr", attrs, Ns::Html, foster);
            }
            "base" | "basefont" | "bgsound" | "link" | "meta" | "command" => {
                self.insert_void(name, attrs, Ns::Html, foster);
            }
            "textarea" => {
                self.insert_push("textarea", attrs, Ns::Html, foster);
            }
            "xmp" => {
                self.close_p_in_button_scope();
                self.reconstruct_formatting(foster);
                self.insert_push("xmp", attrs, Ns::Html, foster);
            }
            "iframe" => {
                self.insert_push("iframe", attrs, Ns::Html, foster);
            }
            "noembed" | "noframes" => {
                self.insert_push(name, attrs, Ns::Html, foster);
            }
            "script" | "style" => {
                self.insert_push(name, attrs, Ns::Html, foster);
            }
            "title" => {
                self.insert_push("title", attrs, Ns::Html, foster);
            }
            "template" => {
                self.insert_push("template", attrs, Ns::Html, foster);
                self.insert_marker();
            }
            "select" => {
                self.reconstruct_formatting(foster);
                self.insert_push("select", attrs, Ns::Html, foster);
            }
            "optgroup" => {
                if self.top_is("option") {
                    self.open_pop();
                }
                self.reconstruct_formatting(foster);
                self.insert_push("optgroup", attrs, Ns::Html, foster);
            }
            "option" => {
                if self.top_is("option") {
                    self.open_pop();
                }
                self.reconstruct_formatting(foster);
                self.insert_push("option", attrs, Ns::Html, foster);
            }
            "rb" | "rtc" | "rt" | "rp" => {
                if self.has_in_scope("ruby", DEFAULT_SCOPE) {
                    self.generate_implied_end_tags(None);
                }
                self.insert_push(name, attrs, Ns::Html, foster);
            }
            "math" => {
                self.reconstruct_formatting(foster);
                let attrs = adjust_mathml_attrs(attrs);
                let id = self.insert_element("math", attrs, Ns::Math, foster);
                if !self_closing {
                    self.open_push(id);
                }
            }
            "svg" => {
                self.reconstruct_formatting(foster);
                let attrs = adjust_svg_attrs(attrs);
                let id = self.insert_element("svg", attrs, Ns::Svg, foster);
                if !self_closing {
                    self.open_push(id);
                }
            }
            "caption" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                // Stray table-structure tags outside a table are kept as
                // elements (existing Foren behaviour / legacy markup support).
                self.insert_push(name, attrs, Ns::Html, foster);
            }
            "col" => {
                self.insert_void("col", attrs, Ns::Html, foster);
            }
            _ => {
                self.reconstruct_formatting(foster);
                if VOID_ELEMENTS.contains(&name) {
                    self.insert_void(name, attrs, Ns::Html, foster);
                } else {
                    self.insert_push(name, attrs, Ns::Html, foster);
                }
            }
        }
    }

    fn in_table_start(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        match name {
            "caption" => {
                self.clear_to_table_context();
                self.insert_push("caption", tag.attrs, Ns::Html, false);
                self.insert_marker();
            }
            "colgroup" => {
                self.clear_to_table_context();
                self.insert_push("colgroup", tag.attrs, Ns::Html, false);
            }
            "col" => {
                self.clear_to_table_context();
                self.insert_push("colgroup", Vec::new(), Ns::Html, false);
                self.start_tag(tag);
            }
            "tbody" | "tfoot" | "thead" => {
                self.clear_to_table_context();
                self.insert_push(name, tag.attrs, Ns::Html, false);
            }
            "td" | "th" | "tr" => {
                self.clear_to_table_context();
                self.insert_push("tbody", Vec::new(), Ns::Html, false);
                self.insert_push("tr", Vec::new(), Ns::Html, false);
                if name == "td" || name == "th" {
                    self.insert_push(name, tag.attrs, Ns::Html, false);
                    self.insert_marker();
                }
            }
            "table" => {
                if self.top_is("table") {
                    self.open_pop();
                } else if let Some(pos) = self.has_in_scope_pos(&["table"], TABLE_SCOPE) {
                    let id = self.stack[pos];
                    if let Some(pos2) = self.stack.iter().rposition(|&x| x == id) {
                        self.open_truncate(pos2);
                    }
                }
                self.start_tag(tag);
            }
            "style" | "script" => {
                self.insert_push(name, tag.attrs, Ns::Html, false);
            }
            "template" => {
                self.insert_push("template", tag.attrs, Ns::Html, false);
                self.insert_marker();
            }
            "input"
                if tag
                    .attrs
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("type"))
                    .and_then(|(_, v)| v.as_deref())
                    .map_or(false, |v| v.eq_ignore_ascii_case("hidden")) =>
            {
                self.insert_void("input", tag.attrs, Ns::Html, false);
            }
            "form" => {
                if self.form_pointer.is_none()
                    && !self
                        .stack
                        .iter()
                        .any(|&id| self.arena.ns(id) == Ns::Html && self.is_name(id, "template"))
                {
                    let id = self.insert_element("form", tag.attrs, Ns::Html, false);
                    self.form_pointer = Some(id);
                }
            }
            _ => self.body_start_tag(tag, true),
        }
    }

    fn in_table_body_start(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        match name {
            "tr" => {
                self.clear_to_table_body_context();
                self.insert_push("tr", tag.attrs, Ns::Html, false);
            }
            "th" | "td" => {
                self.clear_to_table_body_context();
                self.insert_push("tr", Vec::new(), Ns::Html, false);
                self.insert_push(name, tag.attrs, Ns::Html, false);
                self.insert_marker();
            }
            "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" => {
                let has_section = ["tbody", "tfoot", "thead"]
                    .iter()
                    .any(|n| self.has_in_scope(n, TABLE_SCOPE));
                if has_section {
                    self.clear_to_table_body_context();
                    if let Some(top) = self.top() {
                        if name_in(self.arena.name(top), &["tbody", "tfoot", "thead"]) {
                            self.open_pop();
                        }
                    }
                    self.start_tag(tag);
                }
            }
            _ => self.in_table_start(tag),
        }
    }

    fn in_row_start(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        match name {
            "th" | "td" => {
                self.clear_to_row_context();
                self.insert_push(name, tag.attrs, Ns::Html, false);
                self.insert_marker();
            }
            "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" | "tr" => {
                if self.has_in_scope("tr", TABLE_SCOPE) {
                    let id = self.has_in_scope_pos(&["tr"], TABLE_SCOPE).map(|p| self.stack[p]);
                    self.clear_to_row_context();
                    if let Some(id) = id {
                        if let Some(pos) = self.stack.iter().rposition(|&x| x == id) {
                            self.open_truncate(pos);
                        }
                    }
                    self.start_tag(tag);
                }
            }
            _ => self.in_table_start(tag),
        }
    }

    fn in_cell_start(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        match name {
            "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                if self.has_in_scope_pos(&["td", "th"], TABLE_SCOPE).is_some() {
                    self.close_cell();
                    self.start_tag(tag);
                }
            }
            _ => self.body_start_tag(tag, false),
        }
    }

    fn in_caption_start(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        match name {
            "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                if self.has_in_scope("caption", TABLE_SCOPE) {
                    self.close_caption();
                    self.start_tag(tag);
                }
            }
            _ => self.body_start_tag(tag, false),
        }
    }

    fn in_column_group_start(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        match name {
            "col" => {
                self.insert_void("col", tag.attrs, Ns::Html, false);
            }
            "template" => {
                self.insert_push("template", tag.attrs, Ns::Html, false);
                self.insert_marker();
            }
            "html" => self.body_start_tag(tag, false),
            _ => {
                if self.top_is("colgroup") {
                    self.open_pop();
                    self.start_tag(tag);
                }
            }
        }
    }

    fn in_select_start(&mut self, tag: Tag) {
        let name = tag.name.as_str();
        if self.select_has_table_ancestor()
            && matches!(
                name,
                "caption" | "table" | "tbody" | "tfoot" | "thead" | "tr" | "td" | "th"
            )
        {
            self.close_select();
            self.start_tag(tag);
            return;
        }
        match name {
            "option" => {
                if self.top_is("option") {
                    self.open_pop();
                }
                self.insert_push("option", tag.attrs, Ns::Html, false);
            }
            "optgroup" => {
                if self.top_is("option") {
                    self.open_pop();
                }
                if self.top_is("optgroup") {
                    self.open_pop();
                }
                self.insert_push("optgroup", tag.attrs, Ns::Html, false);
            }
            "hr" => {
                if self.top_is("option") {
                    self.open_pop();
                }
                if self.top_is("optgroup") {
                    self.open_pop();
                }
                self.insert_void("hr", tag.attrs, Ns::Html, false);
            }
            "select" => {
                self.close_select();
            }
            "input" | "keygen" | "textarea" => {
                if self.close_select() {
                    self.start_tag(tag);
                }
            }
            "script" => {
                self.insert_push("script", tag.attrs, Ns::Html, false);
            }
            "template" => {
                self.insert_push("template", tag.attrs, Ns::Html, false);
                self.insert_marker();
            }
            "html" => self.body_start_tag(tag, false),
            _ => {}
        }
    }

    // ---- end tags ---------------------------------------------------------

    fn end_tag_other(&mut self, name: &str) {
        if self.open_count(name) == 0 {
            return;
        }
        for idx in (0..self.stack.len()).rev() {
            let id = self.stack[idx];
            if name_eq(self.arena.name(id), name) {
                self.generate_implied_end_tags(Some(name));
                if let Some(pos) = self.stack.iter().rposition(|&x| x == id) {
                    self.open_truncate(pos);
                }
                return;
            }
            if self.is_special(id) {
                return;
            }
        }
    }

    fn end_tag(&mut self, name: String) {
        if let Some(top) = self.top() {
            if self.arena.ns(top) != Ns::Html {
                // Foreign content end tag rules.
                let topmost_html = self
                    .stack
                    .iter()
                    .rposition(|&id| self.arena.ns(id) == Ns::Html);
                let mut matched = None;
                for idx in (0..self.stack.len()).rev() {
                    let id = self.stack[idx];
                    if name_eq(self.arena.name(id), &name) {
                        matched = Some(idx);
                        break;
                    }
                    if self.arena.ns(id) == Ns::Html {
                        break;
                    }
                }
                if let Some(idx) = matched {
                    if topmost_html.map_or(true, |h| idx >= h) {
                        self.open_truncate(idx);
                        return;
                    }
                }
                // No foreign match (or match below an HTML element): fall
                // through to HTML end-tag handling with the foreign element
                // still current, as HTML5 does (e.g. `</p>` inserts an empty
                // p inside the current foreign node).
            }
        }
        match self.mode() {
            Mode::Text => {
                if self
                    .top()
                    .map_or(false, |id| name_eq(self.arena.name(id), &name))
                {
                    self.open_pop();
                }
            }
            Mode::InTable => self.in_table_end(&name),
            Mode::InTableBody => self.in_table_body_end(&name),
            Mode::InRow => self.in_row_end(&name),
            Mode::InCell => self.in_cell_end(&name),
            Mode::InCaption => self.in_caption_end(&name),
            Mode::InColumnGroup => self.in_column_group_end(&name),
            Mode::InSelect => self.in_select_end(&name),
            Mode::Body => self.body_end_tag(&name, false),
        }
    }

    fn body_end_tag(&mut self, name: &str, foster: bool) {
        if FORMATTING_ELEMENTS.contains(&name) {
            self.adoption_agency(name);
            return;
        }
        if name_in(name, BLOCK_END_TAGS) {
            if let Some(pos) = self.has_in_scope_pos(&[name], DEFAULT_SCOPE) {
                let id = self.stack[pos];
                self.generate_implied_end_tags(None);
                if let Some(pos2) = self.stack.iter().rposition(|&x| x == id) {
                    self.open_truncate(pos2);
                }
            }
            return;
        }
        match name {
            "br" => {
                self.reconstruct_formatting(foster);
                self.insert_void("br", Vec::new(), Ns::Html, foster);
            }
            "p" => {
                if self.has_in_scope("p", BUTTON_SCOPE) {
                    self.close_p_in_button_scope();
                } else {
                    self.insert_element("p", Vec::new(), Ns::Html, foster);
                }
            }
            "li" => self.close_in_scope("li", LIST_ITEM_SCOPE, Some("li")),
            "dd" | "dt" => self.close_in_scope(name, DEFAULT_SCOPE, Some(name)),
            n if HEADING_TAGS.contains(&n) => {
                if self.has_in_scope_pos(HEADING_TAGS, DEFAULT_SCOPE).is_some() {
                    self.generate_implied_end_tags(None);
                    for idx in (0..self.stack.len()).rev() {
                        let id = self.stack[idx];
                        if name_in(self.arena.name(id), HEADING_TAGS) {
                            self.open_truncate(idx);
                            break;
                        }
                    }
                }
            }
            "form" => {
                if let Some(id) = self.form_pointer.take() {
                    if self.stack.contains(&id) {
                        self.generate_implied_end_tags(None);
                        if let Some(pos) = self.stack.iter().rposition(|&x| x == id) {
                            self.open_remove(pos);
                        }
                    }
                }
            }
            "applet" | "marquee" | "object" => {
                if let Some(pos) = self.has_in_scope_pos(&[name], DEFAULT_SCOPE) {
                    let id = self.stack[pos];
                    self.generate_implied_end_tags(None);
                    if let Some(pos2) = self.stack.iter().rposition(|&x| x == id) {
                        self.open_truncate(pos2);
                    }
                    self.clear_active_to_marker();
                }
            }
            "template" => self.close_template(),
            "table" => {
                if let Some(pos) = self.has_in_scope_pos(&["table"], TABLE_SCOPE) {
                    let id = self.stack[pos];
                    if let Some(pos2) = self.stack.iter().rposition(|&x| x == id) {
                        self.open_truncate(pos2);
                    }
                }
            }
            "body" | "html" => {
                if let Some(pos) = self.has_in_scope_pos(&[name], DEFAULT_SCOPE) {
                    let id = self.stack[pos];
                    self.generate_implied_end_tags(None);
                    if let Some(pos2) = self.stack.iter().rposition(|&x| x == id) {
                        self.open_truncate(pos2);
                    }
                }
            }
            _ => self.end_tag_other(name),
        }
    }

    fn in_table_end(&mut self, name: &str) {
        match name {
            "table" => {
                if let Some(pos) = self.has_in_scope_pos(&["table"], TABLE_SCOPE) {
                    let id = self.stack[pos];
                    if let Some(pos2) = self.stack.iter().rposition(|&x| x == id) {
                        self.open_truncate(pos2);
                    }
                }
            }
            "template" => self.close_template(),
            "body" | "caption" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th"
            | "thead" | "tr" => {}
            _ => self.body_end_tag(name, true),
        }
    }

    fn in_table_body_end(&mut self, name: &str) {
        match name {
            "tbody" | "tfoot" | "thead" => {
                if self.has_in_scope(name, TABLE_SCOPE) {
                    self.clear_to_table_body_context();
                    if let Some(top) = self.top() {
                        if name_in(self.arena.name(top), &["tbody", "tfoot", "thead"]) {
                            self.open_pop();
                        }
                    }
                }
            }
            "table" => {
                let has_section = ["tbody", "tfoot", "thead"]
                    .iter()
                    .any(|n| self.has_in_scope(n, TABLE_SCOPE));
                if has_section {
                    self.clear_to_table_body_context();
                    if let Some(top) = self.top() {
                        if name_in(self.arena.name(top), &["tbody", "tfoot", "thead"]) {
                            self.open_pop();
                        }
                    }
                    self.end_tag("table".to_string());
                }
            }
            "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" | "tr" => {}
            "template" => self.close_template(),
            _ => self.in_table_end(name),
        }
    }

    fn in_row_end(&mut self, name: &str) {
        match name {
            "tr" => {
                if self.has_in_scope("tr", TABLE_SCOPE) {
                    self.clear_to_row_context();
                    if self.top_is("tr") {
                        self.open_pop();
                    }
                }
            }
            "table" => {
                if self.has_in_scope("tr", TABLE_SCOPE) {
                    self.clear_to_row_context();
                    if self.top_is("tr") {
                        self.open_pop();
                    }
                    self.end_tag("table".to_string());
                }
            }
            "tbody" | "tfoot" | "thead" => {
                if self.has_in_scope(name, TABLE_SCOPE) && self.has_in_scope("tr", TABLE_SCOPE) {
                    self.clear_to_row_context();
                    if self.top_is("tr") {
                        self.open_pop();
                    }
                    self.end_tag(name.to_string());
                }
            }
            "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" => {}
            "template" => self.close_template(),
            _ => self.in_table_end(name),
        }
    }

    fn in_cell_end(&mut self, name: &str) {
        match name {
            "td" | "th" => {
                if self.has_in_scope(name, TABLE_SCOPE) {
                    self.close_cell();
                }
            }
            "table" | "tbody" | "tfoot" | "thead" | "tr" => {
                if self.has_in_scope(name, TABLE_SCOPE) {
                    self.close_cell();
                    self.end_tag(name.to_string());
                }
            }
            "body" | "caption" | "col" | "colgroup" | "html" => {}
            "template" => self.close_template(),
            _ => self.body_end_tag(name, false),
        }
    }

    fn in_caption_end(&mut self, name: &str) {
        match name {
            "caption" => {
                if self.has_in_scope("caption", TABLE_SCOPE) {
                    self.close_caption();
                }
            }
            "table" => {
                if self.has_in_scope("caption", TABLE_SCOPE) {
                    self.close_caption();
                    self.end_tag("table".to_string());
                }
            }
            "body" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th" | "thead"
            | "tr" => {}
            "template" => self.close_template(),
            _ => self.body_end_tag(name, false),
        }
    }

    fn in_column_group_end(&mut self, name: &str) {
        match name {
            "colgroup" => {
                if self.top_is("colgroup") {
                    self.open_pop();
                }
            }
            "col" => {}
            "template" => self.close_template(),
            _ => {
                if self.top_is("colgroup") {
                    self.open_pop();
                    self.end_tag(name.to_string());
                }
            }
        }
    }

    fn in_select_end(&mut self, name: &str) {
        if self.select_has_table_ancestor()
            && matches!(
                name,
                "caption" | "table" | "tbody" | "tfoot" | "thead" | "tr" | "td" | "th"
            )
        {
            if self.has_in_scope(name, TABLE_SCOPE) {
                self.close_select();
                self.end_tag(name.to_string());
            }
            return;
        }
        match name {
            "optgroup" => {
                if self.top_is("option") && self.stack.len() >= 2 {
                    let under = self.stack[self.stack.len() - 2];
                    if self.is_name(under, "optgroup") {
                        self.open_pop();
                    }
                }
                if self.top_is("optgroup") {
                    self.open_pop();
                }
            }
            "option" => {
                if self.top_is("option") {
                    self.open_pop();
                }
            }
            "select" => {
                self.close_select();
            }
            "template" => self.close_template(),
            _ => {}
        }
    }

    // ---- document finalization -------------------------------------------

    fn finish(mut self) -> Element {
        // HTML5 EOF: pop all remaining open elements (the DOM is already built).
        self.open_clear();

        enum Task {
            Visit(usize),
            Finish(usize),
        }
        let mut tasks = vec![Task::Visit(0)];
        let mut built: Vec<Node> = Vec::new();
        while let Some(task) = tasks.pop() {
            match task {
                Task::Visit(id) => match &self.arena.nodes[id] {
                    ANode::Text(text) => built.push(Node::Text(text.clone())),
                    ANode::Document { children } => {
                        tasks.push(Task::Finish(id));
                        for &child in children.iter().rev() {
                            tasks.push(Task::Visit(child));
                        }
                    }
                    ANode::Element { children, .. } => {
                        tasks.push(Task::Finish(id));
                        for &child in children.iter().rev() {
                            tasks.push(Task::Visit(child));
                        }
                    }
                },
                Task::Finish(id) => {
                    let child_ids = match &self.arena.nodes[id] {
                        ANode::Document { children } | ANode::Element { children, .. } => {
                            children.clone()
                        }
                        ANode::Text(_) => Vec::new(),
                    };
                    let start = built.len() - child_ids.len();
                    let children = built.split_off(start);
                    let (name, attrs) = match &self.arena.nodes[id] {
                        ANode::Document { .. } => ("#document".to_string(), Vec::new()),
                        ANode::Element { name, attrs, .. } => (name.clone(), attrs.clone()),
                        ANode::Text(_) => ("".to_string(), Vec::new()),
                    };
                    built.push(Node::Element(Element {
                        name,
                        attrs,
                        children,
                    }));
                }
            }
        }
        match built.pop() {
            Some(Node::Element(ref mut root)) => Element {
                name: root.name.clone(),
                attrs: root.attrs.clone(),
                children: std::mem::take(&mut root.children),
            },
            _ => Element {
                name: "#document".to_string(),
                attrs: Vec::new(),
                children: Vec::new(),
            },
        }
    }
}

/// Parse a document into a forgiving element tree rooted at `#document`.
///
/// The tree builder follows the HTML5 insertion modes for the common cases:
/// void elements, optional end tags (p, li, dd/dt, rb/rt/rp, option/optgroup,
/// table cells/rows/sections/caption/colgroup), table insertion modes with
/// implicit tbody/tr for stray rows/cells and foster parenting, select
/// restrictions, active formatting reconstruction with markers and a basic
/// adoption agency, template markers, and foreign SVG/MathML content with
/// case adjustments, self-closing elements, breakout tags and integration
/// points. `#document` is kept as the root so existing callers see the same
/// shape (no synthetic html/head/body wrappers).
pub fn parse(input: &str) -> Element {
    let mut builder = TreeBuilder::new();
    for token in tokenize(input) {
        match token {
            Token::Doctype(_) | Token::Comment(_) => {}
            Token::Text(t) => builder.text(t),
            Token::StartTag(tag) => builder.start_tag(tag),
            Token::EndTag(name) => builder.end_tag(name),
        }
    }
    builder.finish()
}

// ---------------------------------------------------------------------------
// Responsive / lazy image resolution
// ---------------------------------------------------------------------------

/// Viewport width (in CSS pixels) assumed when resolving `srcset`/`sizes` if
/// the caller does not provide one. `fetch_page` does not know the real window
/// size at parse time, so it uses this default.
pub const DEFAULT_IMAGE_VIEWPORT_WIDTH: f32 = 1280.0;

/// Device pixel ratio assumed for density (`1x`, `2x`) candidate selection.
pub const DEFAULT_IMAGE_DPR: f32 = 1.0;

#[derive(Debug, Clone, PartialEq)]
struct SrcsetCandidate {
    url: String,
    width: Option<f32>,
    density: Option<f32>,
}

fn non_empty_attr<'a>(el: &'a Element, name: &str) -> Option<&'a str> {
    el.attr(name).map(str::trim).filter(|v| !v.is_empty())
}

fn first_non_empty_attr<'a>(el: &'a Element, names: &[&str]) -> Option<&'a str> {
    names.iter().find_map(|name| non_empty_attr(el, name))
}

/// Set (or append) an attribute on an element, matching existing names
/// case-insensitively and preserving the original spelling/position.
fn set_attr_value(el: &mut Element, name: &str, value: &str) {
    if let Some((_, slot)) = el
        .attrs
        .iter_mut()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
    {
        *slot = Some(value.to_string());
    } else {
        el.attrs.push((name.to_string(), Some(value.to_string())));
    }
}

/// Parse an HTML `srcset` attribute into candidates.
///
/// Supports width (`640w`) and pixel-density (`2x`, `1.5x`) descriptors and
/// whitespace/newlines between candidates. `data:` URLs (which may contain
/// commas) are tokenized correctly but skipped: they cannot be probed over
/// HTTP and are usually inline placeholders. A candidate with no descriptor
/// defaults to `1x`.
fn parse_srcset(input: &str) -> Vec<SrcsetCandidate> {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < len {
        while i < len && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= len {
            break;
        }
        let url_start = i;
        let is_data = len - i >= 5 && bytes[i..i + 5].eq_ignore_ascii_case(b"data:");
        while i < len {
            let b = bytes[i];
            if b.is_ascii_whitespace() {
                break;
            }
            if b == b',' && !is_data {
                break;
            }
            i += 1;
        }
        let mut url = &input[url_start..i];
        let mut width: Option<f32> = None;
        let mut density: Option<f32> = None;

        if url.ends_with(',') {
            // A trailing comma terminates a descriptor-less candidate.
            url = url.trim_end_matches(',');
        } else {
            let mut j = i;
            while j < len && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < len && bytes[j] != b',' {
                let desc_start = j;
                while j < len && bytes[j] != b',' {
                    j += 1;
                }
                for token in input[desc_start..j].split_ascii_whitespace() {
                    if let Some(num) = token.strip_suffix('w').or_else(|| token.strip_suffix('W')) {
                        if let Ok(v) = num.parse::<f32>() {
                            if v.is_finite() && v > 0.0 {
                                width = Some(v);
                            }
                        }
                    } else if let Some(num) =
                        token.strip_suffix('x').or_else(|| token.strip_suffix('X'))
                    {
                        if let Ok(v) = num.parse::<f32>() {
                            if v.is_finite() && v > 0.0 {
                                density = Some(v);
                            }
                        }
                    }
                }
                i = j;
            }
        }
        if i < len && bytes[i] == b',' {
            i += 1;
        }
        if url.is_empty() || is_data {
            continue;
        }
        if width.is_none() && density.is_none() {
            density = Some(1.0);
        }
        out.push(SrcsetCandidate {
            url: url.to_string(),
            width,
            density: if width.is_some() { None } else { density },
        });
    }
    out
}

fn parse_sizes_length(value: &str, viewport_width: f32) -> Option<f32> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_ascii_lowercase();
    let (num, unit) = if let Some(n) = lower.strip_suffix("vw") {
        (n, "vw")
    } else if let Some(n) = lower.strip_suffix("px") {
        (n, "px")
    } else {
        return None;
    };
    let n: f32 = num.trim().parse().ok()?;
    if !n.is_finite() || n < 0.0 {
        return None;
    }
    Some(if unit == "vw" {
        viewport_width * n / 100.0
    } else {
        n
    })
}

/// Compute the CSS layout width requested by an HTML `sizes` attribute.
///
/// Only simple `vw` and `px` values are understood. Media conditions such as
/// `(max-width: 600px)` are ignored (their condition is skipped and the value
/// after it is used); `calc(...)` and other complex expressions fall back to
/// the next comma-separated entry, and finally to `100vw` (the viewport
/// width).
pub fn parse_sizes_width(sizes: &str, viewport_width: f32) -> f32 {
    let vw = if viewport_width.is_finite() && viewport_width > 0.0 {
        viewport_width
    } else {
        DEFAULT_IMAGE_VIEWPORT_WIDTH
    };
    for part in sizes.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let value_part = if part.starts_with('(') {
            let Some(close) = part.find(')') else {
                continue;
            };
            part[close + 1..].trim()
        } else {
            part
        };
        if value_part.is_empty() || value_part.contains('(') {
            continue;
        }
        if let Some(width) = parse_sizes_length(value_part, vw) {
            return width;
        }
    }
    vw
}

/// Pick a candidate URL from a `srcset` attribute.
///
/// Width descriptors: the needed width is `sizes * DPR` (default `100vw`), and
/// the smallest candidate at least that wide is chosen, falling back to the
/// largest candidate when every candidate is too small. Density descriptors:
/// the smallest density at least `DPR` is chosen (so `1x` wins at DPR 1),
/// falling back to the largest density. Candidates without descriptors count
/// as `1x`.
pub fn select_srcset_candidate(
    srcset: &str,
    sizes: Option<&str>,
    viewport_width: f32,
    dpr: f32,
) -> Option<String> {
    let candidates = parse_srcset(srcset);
    if candidates.is_empty() {
        return None;
    }
    let viewport = if viewport_width.is_finite() && viewport_width > 0.0 {
        viewport_width
    } else {
        DEFAULT_IMAGE_VIEWPORT_WIDTH
    };
    let dpr = if dpr.is_finite() && dpr > 0.0 {
        dpr
    } else {
        DEFAULT_IMAGE_DPR
    };

    let widths: Vec<&SrcsetCandidate> = candidates.iter().filter(|c| c.width.is_some()).collect();
    if !widths.is_empty() {
        let needed = parse_sizes_width(sizes.unwrap_or(""), viewport) * dpr;
        let mut best: Option<&SrcsetCandidate> = None;
        for c in &widths {
            let w = c.width.unwrap_or(0.0);
            if w + 0.0001 >= needed && best.map_or(true, |b| w < b.width.unwrap_or(f32::MAX)) {
                best = Some(*c);
            }
        }
        if best.is_none() {
            for c in &widths {
                let w = c.width.unwrap_or(0.0);
                if best.map_or(true, |b| w > b.width.unwrap_or(0.0)) {
                    best = Some(*c);
                }
            }
        }
        return best.map(|c| c.url.clone());
    }

    let mut best: Option<&SrcsetCandidate> = None;
    for c in &candidates {
        let d = c.density.unwrap_or(1.0);
        if d + 0.0001 >= dpr
            && best.map_or(true, |b| d < b.density.unwrap_or(f32::MAX))
        {
            best = Some(c);
        }
    }
    if best.is_none() {
        for c in &candidates {
            let d = c.density.unwrap_or(1.0);
            if best.map_or(true, |b| d > b.density.unwrap_or(0.0)) {
                best = Some(c);
            }
        }
    }
    best.map(|c| c.url.clone())
}

fn source_type_supported(type_attr: Option<&str>) -> bool {
    let Some(raw) = type_attr else {
        return true;
    };
    let mime = raw.split(';').next().unwrap_or("").trim();
    if mime.is_empty() {
        return true;
    }
    matches!(
        mime.to_ascii_lowercase().as_str(),
        "image/svg+xml" | "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    )
}

fn is_placeholder_image_src(src: &str) -> bool {
    let src = src.trim();
    if src.is_empty() {
        return true;
    }
    let lower = src.to_ascii_lowercase();
    if !lower.starts_with("data:") {
        return false;
    }
    // Transparent 1x1 GIF shims (`R0lGODlhAQAB...`) and tiny inline SVG
    // placeholders are common lazy-loading stand-ins.
    if lower.starts_with("data:image/gif") && lower.contains("r0lgodlhaqab") {
        return true;
    }
    if lower.starts_with("data:image/svg+xml") {
        return lower.contains("1x1")
            || lower.contains("width='1'")
            || lower.contains("width=\"1\"")
            || lower.contains("viewbox='0 0 1 1'")
            || lower.contains("viewbox=\"0 0 1 1\"")
            || lower.len() < 300;
    }
    false
}

/// Resolve one `<img>` from its own `srcset`/`sizes` and lazy-loading
/// fallback attributes (`data-src`, `data-original`, `data-lazy-src`,
/// `data-srcset`). The selected URL is written to `src`.
fn resolve_image_element(el: &mut Element, viewport_width: f32, dpr: f32) {
    let src_raw = el.attr("src").map(str::trim).unwrap_or("").to_string();
    let placeholder = is_placeholder_image_src(&src_raw);
    let lazy_src = first_non_empty_attr(el, &["data-src", "data-original", "data-lazy-src"])
        .map(str::to_string);
    let sizes = non_empty_attr(el, "sizes").map(str::to_string);
    let srcset = non_empty_attr(el, "srcset")
        .or_else(|| non_empty_attr(el, "data-srcset"))
        .map(str::to_string);

    let chosen = srcset.as_deref().and_then(|ss| {
        select_srcset_candidate(ss, sizes.as_deref(), viewport_width, dpr)
    });
    if let Some(url) = chosen {
        set_attr_value(el, "src", &url);
        return;
    }
    // Only replace a missing/placeholder `src` with a lazy URL; a real,
    // non-empty `src` is left untouched when no srcset selected a winner.
    if placeholder {
        if let Some(src) = lazy_src {
            set_attr_value(el, "src", &src);
        }
    }
}

#[derive(Clone)]
struct SourceCandidate {
    type_attr: Option<String>,
    srcset: Option<String>,
    data_srcset: Option<String>,
    sizes: Option<String>,
}

/// Resolve direct `<img>` children of a `<picture>` element using preceding
/// `<source>` siblings. The first `<source>` whose `type` is absent/empty or a
/// supported MIME type (`svg+xml`, `png`, `jpeg`, `gif`, `webp`) and whose
/// `srcset` (or `data-srcset` fallback) yields a usable candidate wins.
/// `media` conditions are not evaluated. If no source is usable the `<img>`'s
/// own `src`/`srcset` fallback is resolved instead.
fn resolve_picture_element(picture: &mut Element, viewport_width: f32, dpr: f32) {
    let mut targets: Vec<(usize, Vec<SourceCandidate>)> = Vec::new();
    let mut preceding: Vec<SourceCandidate> = Vec::new();
    for (idx, child) in picture.children.iter().enumerate() {
        let Node::Element(e) = child else {
            continue;
        };
        if e.name.eq_ignore_ascii_case("source") {
            preceding.push(SourceCandidate {
                type_attr: e.attr("type").map(str::to_string),
                srcset: non_empty_attr(e, "srcset").map(str::to_string),
                data_srcset: non_empty_attr(e, "data-srcset").map(str::to_string),
                sizes: non_empty_attr(e, "sizes").map(str::to_string),
            });
        } else if e.name.eq_ignore_ascii_case("img") {
            targets.push((idx, preceding.clone()));
        }
    }
    for (img_idx, sources) in targets {
        let img_sizes = {
            let Node::Element(img) = &picture.children[img_idx] else {
                continue;
            };
            non_empty_attr(img, "sizes").map(str::to_string)
        };
        let mut chosen: Option<String> = None;
        for src in &sources {
            if !source_type_supported(src.type_attr.as_deref()) {
                continue;
            }
            let Some(srcset) = src.srcset.as_deref().or(src.data_srcset.as_deref()) else {
                continue;
            };
            let sizes = img_sizes.as_deref().or(src.sizes.as_deref());
            if let Some(url) = select_srcset_candidate(srcset, sizes, viewport_width, dpr) {
                chosen = Some(url);
                break;
            }
        }
        let Node::Element(img) = &mut picture.children[img_idx] else {
            continue;
        };
        if let Some(url) = chosen {
            set_attr_value(img, "src", &url);
        } else {
            resolve_image_element(img, viewport_width, dpr);
        }
    }
}

/// Resolve `<picture>`/`<source>`, `srcset`/`sizes` and lazy-loading image
/// attributes across a document using [`DEFAULT_IMAGE_VIEWPORT_WIDTH`] and
/// [`DEFAULT_IMAGE_DPR`]. Selected URLs are written to each `<img>`'s `src`
/// attribute so layout, JS and image probing see the real resource. Original
/// `srcset`/`data-*` attributes are preserved.
pub fn resolve_responsive_images(doc: &mut Element) {
    resolve_responsive_images_with_viewport(
        doc,
        DEFAULT_IMAGE_VIEWPORT_WIDTH,
        DEFAULT_IMAGE_DPR,
    );
}

/// Like [`resolve_responsive_images`], but with an explicit CSS-pixel viewport
/// width and device pixel ratio. Non-positive/non-finite values fall back to
/// the defaults.
pub fn resolve_responsive_images_with_viewport(doc: &mut Element, viewport_width: f32, dpr: f32) {
    let viewport_width = if viewport_width.is_finite() && viewport_width > 0.0 {
        viewport_width
    } else {
        DEFAULT_IMAGE_VIEWPORT_WIDTH
    };
    let dpr = if dpr.is_finite() && dpr > 0.0 {
        dpr
    } else {
        DEFAULT_IMAGE_DPR
    };
    let mut stack: Vec<&mut Element> = vec![doc];
    while let Some(el) = stack.pop() {
        if el.name.eq_ignore_ascii_case("picture") {
            resolve_picture_element(el, viewport_width, dpr);
            // Direct <img> children were resolved above; push the rest so
            // nested pictures/images elsewhere in the tree are still visited.
            for child in el.children.iter_mut().rev() {
                if let Node::Element(child_el) = child {
                    if child_el.name.eq_ignore_ascii_case("img") {
                        continue;
                    }
                    stack.push(child_el);
                }
            }
            continue;
        }
        if el.name.eq_ignore_ascii_case("img") {
            resolve_image_element(el, viewport_width, dpr);
            continue;
        }
        for child in el.children.iter_mut().rev() {
            if let Node::Element(child_el) = child {
                stack.push(child_el);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Serialization
// ---------------------------------------------------------------------------

fn push_escaped_text(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

fn push_escaped_attr(out: &mut String, value: &str) {
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            _ => out.push(ch),
        }
    }
}

fn push_lowercase(out: &mut String, value: &str) {
    if value.bytes().all(|b| !b.is_ascii_uppercase()) {
        out.push_str(value);
    } else {
        for ch in value.chars() {
            out.push(ch.to_ascii_lowercase());
        }
    }
}

/// Serialize the children of a `#document` root back into HTML.
///
/// The serializer emits lowercase tag/attribute names, leaves void elements
/// without end tags, escapes text (`&`, `<`, `>`) and attribute values (`&`,
/// `"`, `<`), and writes raw text inside `script`, `style`, `xmp`, `iframe`,
/// `noembed`, `noframes` and `plaintext` verbatim. `title` and `textarea`
/// (RCDATA) text is escaped normally. The tree walk is iterative so deeply
/// nested documents do not overflow the stack.
pub fn serialize_document(doc: &Element) -> String {
    enum Action<'a> {
        Node(&'a Node, bool),
        Close(&'a str),
    }

    let mut out = String::new();
    let mut stack: Vec<Action<'_>> = Vec::new();
    for child in doc.children.iter().rev() {
        stack.push(Action::Node(child, false));
    }
    while let Some(action) = stack.pop() {
        match action {
            Action::Close(name) => {
                out.push_str("</");
                push_lowercase(&mut out, name);
                out.push('>');
            }
            Action::Node(Node::Text(text), raw) => {
                if raw {
                    out.push_str(text);
                } else {
                    push_escaped_text(&mut out, text);
                }
            }
            Action::Node(Node::Element(el), _) => {
                let lower_name = el.name.to_ascii_lowercase();
                out.push('<');
                out.push_str(&lower_name);
                for (key, value) in &el.attrs {
                    out.push(' ');
                    push_lowercase(&mut out, key);
                    if let Some(value) = value {
                        out.push_str("=\"");
                        push_escaped_attr(&mut out, value);
                        out.push('"');
                    }
                }
                out.push('>');
                if VOID_ELEMENTS.contains(&lower_name.as_str()) {
                    continue;
                }
                // `plaintext` consumes the rest of the document, so it has no
                // meaningful end tag; omitting it keeps parse -> serialize ->
                // parse stable for its raw text child.
                if lower_name != "plaintext" {
                    stack.push(Action::Close(el.name.as_str()));
                }
                let raw_children = matches!(
                    lower_name.as_str(),
                    "script" | "style" | "xmp" | "iframe" | "noembed" | "noframes" | "plaintext"
                );
                for child in el.children.iter().rev() {
                    stack.push(Action::Node(child, raw_children));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_basic_document() {
        let tokens = tokenize("<!DOCTYPE html><p class=\"hi\" id=x hidden>Hello &amp; bye</p>");
        assert_eq!(
            tokens,
            vec![
                Token::Doctype("DOCTYPE html".to_string()),
                Token::StartTag(Tag {
                    name: "p".to_string(),
                    attrs: vec![
                        ("class".to_string(), Some("hi".to_string())),
                        ("id".to_string(), Some("x".to_string())),
                        ("hidden".to_string(), None),
                    ],
                    self_closing: false,
                }),
                Token::Text("Hello & bye".to_string()),
                Token::EndTag("p".to_string()),
            ]
        );
    }

    #[test]
    fn comments_and_stray_lt() {
        let tokens = tokenize("<!-- secret --><div>1 < 2</div>");
        assert_eq!(tokens[0], Token::Comment(" secret ".to_string()));
        assert_eq!(tokens[2], Token::Text("1 < 2".to_string()));
    }

    #[test]
    fn script_content_is_raw_text() {
        let tokens = tokenize("<script>if (a < b) { x = \"</div>\"; }</script><p>ok</p>");
        assert_eq!(tokens[0], Token::StartTag(Tag { name: "script".into(), attrs: vec![], self_closing: false }));
        assert_eq!(tokens[1], Token::Text("if (a < b) { x = \"</div>\"; }".into()));
        assert_eq!(tokens[2], Token::EndTag("script".into()));
        assert_eq!(tokens[3], Token::StartTag(Tag { name: "p".into(), attrs: vec![], self_closing: false }));
    }

    #[test]
    fn decodes_named_and_numeric_entities() {
        assert_eq!(decode_entities("&lt;a href=&quot;x&quot;&gt; &#65;&#x42; &nbsp;&unknown; &#x1F600;"), "<a href=\"x\"> AB \u{a0}&unknown; 😀");
    }

    #[test]
    fn builds_tree_with_void_elements() {
        let doc = parse(
            "<html><body><h1>Title</h1><br><p>One<p>Two<img src=\"a.png\"></body></html>",
        );
        let body = doc.find("body").unwrap();
        let h1 = body.find("h1").unwrap();
        assert_eq!(h1.text_content(), "Title");
        let paragraphs: Vec<_> = body.elements().filter(|e| e.name == "p").collect();
        assert_eq!(paragraphs.len(), 2);
        assert_eq!(paragraphs[1].attr("class"), None);
        assert!(paragraphs[0].elements().all(|e| e.name != "p"));
        assert_eq!(paragraphs[1].find("img").unwrap().attr("src"), Some("a.png"));
    }

    #[test]
    fn block_start_tags_implicitly_close_p() {
        let doc = parse("<div><p><span>one<div>two</div></div>");
        let div = doc.find("div").unwrap();
        let p = div.elements().next().unwrap();
        assert_eq!(p.name, "p");
        assert_eq!(p.text_content(), "one");
        let inner_div = div.elements().nth(1).unwrap();
        assert_eq!(inner_div.name, "div");
        assert_eq!(inner_div.text_content(), "two");
        // <li> closes a previous open <li> even inside nested inline content.
        let doc2 = parse("<ul><li><b>one<li>two</ul>");
        let lis: Vec<&Element> = doc2
            .find("ul")
            .unwrap()
            .elements()
            .filter(|e| e.name == "li")
            .collect();
        assert_eq!(lis.len(), 2);
        assert_eq!(lis[0].text_content(), "one");
        assert_eq!(lis[1].text_content(), "two");
    }

    #[test]
    fn tolerates_unclosed_and_mismatched_tags() {
        let doc = parse("<div><b>bold<i>both</b>still i</div><span>tail");
        let div = doc.find("div").unwrap();
        assert_eq!(div.text_content(), "boldbothstill i");
        // Like HTML5's adoption agency: <i> stays "active" after </b> closes the
        // stack up to <b>, then is reconstructed around the following text.
        let b = div.elements().next().unwrap();
        assert_eq!(b.name, "b");
        let inner_i = b.elements().next().unwrap();
        assert_eq!(inner_i.name, "i");
        assert_eq!(inner_i.text_content(), "both");
        let reopened_i = div.elements().nth(1).unwrap();
        assert_eq!(reopened_i.name, "i");
        assert_eq!(reopened_i.text_content(), "still i");
        assert_eq!(doc.find("span").unwrap().text_content(), "tail");
    }

    #[test]
    fn decodes_extended_html5_named_entities() {
        assert_eq!(
            decode_entities("&euro; &pound; &yen; &cent; &copy; &reg; &trade;"),
            "€ £ ¥ ¢ © ® ™"
        );
        assert_eq!(
            decode_entities("&larr; &rarr; &uarr; &darr; &harr; &lArr; &rArr;"),
            "← → ↑ ↓ ↔ ⇐ ⇒"
        );
        assert_eq!(
            decode_entities("&alpha; &beta; &pi; &Omega; &infin; &le; &ge; &ne; &times; &divide;"),
            "α β π Ω ∞ ≤ ≥ ≠ × ÷"
        );
        assert_eq!(
            decode_entities("&mdash; &ndash; &hellip; &lsquo;x&rsquo; &ldquo;y&rdquo;"),
            "— – … ‘x’ “y”"
        );
        assert_eq!(
            decode_entities("&ouml; &Uuml; &ntilde; &ccedil; &szlig; &aring;"),
            "ö Ü ñ ç ß å"
        );
        assert_eq!(
            decode_entities("&forall; &exist; &empty; &nabla; &isin; &notin; &sum; &prod; &radic;"),
            "∀ ∃ ∅ ∇ ∈ ∉ ∑ ∏ √"
        );
        assert_eq!(
            decode_entities("&spades; &hearts; &diams; &clubs; &check;"),
            "♠ ♥ ♦ ♣ ✓"
        );
        assert_eq!(decode_entities("&CounterClockwiseContourIntegral;"), "∳");
    }

    #[test]
    fn closes_table_cells_and_rows_implicitly() {
        let doc = parse("<table><tr><td>A<td>B<tr><td>C<td>D</table>");
        let table = doc.find("table").unwrap();
        // HTML5 table insertion modes create an implicit tbody around rows.
        let tbody = table.elements().find(|e| e.name == "tbody").unwrap();
        let rows: Vec<&Element> = tbody.elements().filter(|e| e.name == "tr").collect();
        assert_eq!(rows.len(), 2, "implicit </tr> and </td>");
        let r0: Vec<&Element> = rows[0].elements().filter(|e| e.name == "td").collect();
        assert_eq!(r0.len(), 2);
        assert_eq!(r0[0].text_content(), "A");
        assert_eq!(r0[1].text_content(), "B");
        let r1: Vec<&Element> = rows[1].elements().filter(|e| e.name == "td").collect();
        assert_eq!(r1.len(), 2);
        assert_eq!(r1[1].text_content(), "D");

        // A nested table must not implicitly close the outer cell.
        let doc2 = parse("<table><tr><td>X<table><tr><td>Y<tr><td>Z</table>W</td></tr></table>");
        let outer = doc2.find("table").unwrap();
        let outer_td = outer.find("td").unwrap();
        let text = outer_td.text_content();
        assert!(text.starts_with('X') && text.ends_with('W'), "outer cell: {text}");
        let nested = outer_td.find("table").unwrap();
        let nested_tbody = nested.elements().find(|e| e.name == "tbody").unwrap();
        let nested_rows: Vec<&Element> =
            nested_tbody.elements().filter(|e| e.name == "tr").collect();
        assert_eq!(nested_rows.len(), 2, "nested table rows");
    }

    #[test]
    fn decodes_numeric_references_and_windows_1252_rules() {
        assert_eq!(decode_entities("&#65;&#x42;&#x1F600;"), "AB😀");
        assert_eq!(
            decode_entities("&#128; &#147; &#151; &#153; &#x80;"),
            "€ “ — ™ €"
        );
        assert_eq!(
            decode_entities("&#0; &#xD800; &#x110000; &#1114112;"),
            "\u{FFFD} \u{FFFD} \u{FFFD} \u{FFFD}"
        );
        assert_eq!(decode_entities("&#x1f600"), "😀");
        assert_eq!(decode_entities("&amp &lt &gt &quot &nbsp"), "& < > \" \u{a0}");
        assert_eq!(
            decode_entities("&ampersand; &unknown; A&B"),
            "&ampersand; &unknown; A&B"
        );
        assert_eq!(decode_entities("&amp=1"), "&amp=1");
    }

    // ---- Stage A: HTML tokenizer / tree-builder conformance ----------------

    fn shape(el: &Element) -> String {
        fn walk(node: &Node, out: &mut String) {
            match node {
                Node::Text(t) => out.push_str(&format!("{:?}", t)),
                Node::Element(e) => {
                    out.push('<');
                    out.push_str(&e.name);
                    for (k, v) in &e.attrs {
                        out.push(' ');
                        out.push_str(k);
                        if let Some(v) = v {
                            out.push('=');
                            out.push_str(&format!("{:?}", v));
                        }
                    }
                    out.push('>');
                    if !VOID_ELEMENTS.contains(&e.name.as_str()) {
                        for child in &e.children {
                            walk(child, out);
                        }
                        out.push_str("</");
                        out.push_str(&e.name);
                        out.push('>');
                    }
                }
            }
        }
        let mut out = String::new();
        for child in &el.children {
            walk(child, &mut out);
        }
        out
    }

    fn start(name: &str) -> Token {
        Token::StartTag(Tag {
            name: name.to_string(),
            attrs: Vec::new(),
            self_closing: false,
        })
    }

    #[test]
    fn rcdata_title_and_textarea_decode_entities() {
        let tokens = tokenize("<title>A &amp; <b> B</title ><textarea>x &lt; y</textarea>");
        assert_eq!(
            tokens,
            vec![
                start("title"),
                Token::Text("A & <b> B".to_string()),
                Token::EndTag("title".to_string()),
                start("textarea"),
                Token::Text("x < y".to_string()),
                Token::EndTag("textarea".to_string()),
            ]
        );
    }

    #[test]
    fn raw_text_elements_do_not_decode_and_require_end_boundary() {
        for tag in ["xmp", "iframe", "noembed", "noframes"] {
            let html = format!("<{tag}>a &amp; <b></{tag}x>c</{tag}>after");
            let tokens = tokenize(&html);
            assert_eq!(tokens[0], start(tag), "{tag}");
            assert_eq!(
                tokens[1],
                Token::Text(format!("a &amp; <b></{tag}x>c")),
                "{tag}"
            );
            assert_eq!(tokens[2], Token::EndTag(tag.to_string()), "{tag}");
            assert_eq!(tokens[3], Token::Text("after".to_string()), "{tag}");
        }
    }

    #[test]
    fn script_and_style_end_tag_requires_boundary_and_is_case_insensitive() {
        let tokens = tokenize(
            "<script>var x='</scriptx>';</SCRIPT ><style>a</styleX>b</StYlE>",
        );
        assert_eq!(tokens[0], start("script"));
        assert_eq!(
            tokens[1],
            Token::Text("var x='</scriptx>';".to_string())
        );
        assert_eq!(tokens[2], Token::EndTag("script".to_string()));
        assert_eq!(tokens[3], start("style"));
        assert_eq!(tokens[4], Token::Text("a</styleX>b".to_string()));
        assert_eq!(tokens[5], Token::EndTag("style".to_string()));
    }

    #[test]
    fn plaintext_consumes_rest_of_input() {
        let tokens = tokenize("<plaintext>a <b>&amp;</plaintext>");
        assert_eq!(
            tokens,
            vec![
                start("plaintext"),
                Token::Text("a <b>&amp;</plaintext>".to_string()),
            ]
        );
        assert_eq!(
            shape(&parse("<plaintext>a <b>&amp;</plaintext>")),
            "<plaintext>\"a <b>&amp;</plaintext>\"</plaintext>"
        );
    }

    #[test]
    fn self_closing_ignored_for_normal_html_non_void_elements() {
        let doc = parse("<div/>one<br/>two<span/>three</span>");
        assert_eq!(
            shape(&doc),
            "<div>\"one\"<br>\"two\"<span>\"three\"</span></div>"
        );
        // A trailing slash in an unquoted attribute value is part of the value.
        let tokens = tokenize("<div a=b/><p/>");
        assert_eq!(
            tokens[0],
            Token::StartTag(Tag {
                name: "div".to_string(),
                attrs: vec![("a".to_string(), Some("b/".to_string()))],
                self_closing: false,
            })
        );
        assert_eq!(
            tokens[1],
            Token::StartTag(Tag {
                name: "p".to_string(),
                attrs: Vec::new(),
                self_closing: true,
            })
        );
    }

    #[test]
    fn foreign_svg_math_self_closing_and_lowercase_names() {
        let doc = parse(
            "<svg viewBox=\"0 0 1 1\"><path d=\"M0\"/><rect/><g><line/></g></svg><math><mi>x</mi></math><p>after</p>",
        );
        let top: Vec<&str> = doc.elements().map(|e| e.name.as_str()).collect();
        assert_eq!(top, vec!["svg", "math", "p"]);
        let svg = doc.find("svg").unwrap();
        assert_eq!(svg.attr("viewbox"), Some("0 0 1 1"));
        let svg_children: Vec<&str> = svg.elements().map(|e| e.name.as_str()).collect();
        assert_eq!(svg_children, vec!["path", "rect", "g"]);
        assert_eq!(
            svg.elements().nth(2).unwrap().elements().next().unwrap().name,
            "line"
        );
        assert!(svg.elements().all(|e| e.name != "p"));
        assert_eq!(doc.find("p").unwrap().text_content(), "after");
        assert_eq!(doc.find("math").unwrap().find("mi").unwrap().text_content(), "x");
    }

    #[test]
    fn duplicate_attributes_keep_first() {
        let doc = parse("<div ID=one id=two class='a' CLASS=b>");
        let div = doc.find("div").unwrap();
        assert_eq!(
            div.attrs,
            vec![
                ("id".to_string(), Some("one".to_string())),
                ("class".to_string(), Some("a".to_string())),
            ]
        );
    }

    #[test]
    fn input_preprocessing_normalizes_newlines_and_nul() {
        let tokens = tokenize("a\r\nb\rc\0d<div title=\"x\r\ny\0z\">");
        assert_eq!(tokens[0], Token::Text("a\nb\nc\u{FFFD}d".to_string()));
        match &tokens[1] {
            Token::StartTag(tag) => {
                assert_eq!(tag.attrs, vec![("title".to_string(), Some("x\ny\u{FFFD}z".to_string()))]);
            }
            other => panic!("unexpected token {other:?}"),
        }
    }

    #[test]
    fn bogus_comments_and_processing_instructions_are_robust() {
        let tokens = tokenize("<!foo><?php echo 1 ?>x</>y");
        assert_eq!(
            tokens,
            vec![
                Token::Comment("foo".to_string()),
                Token::Comment("?php echo 1 ?".to_string()),
                Token::Text("x".to_string()),
                Token::Text("y".to_string()),
            ]
        );
        assert_eq!(shape(&parse("<!foo><?php echo 1 ?>x</>y")), "\"xy\"");
        assert_eq!(tokenize("</>"), Vec::<Token>::new());
        assert_eq!(tokenize("<!foo"), vec![Token::Comment("foo".to_string())]);
    }

    #[test]
    fn unquoted_attributes_allow_slash_equals_quotes_and_backtick() {
        let doc = parse("<div a=b/c d=e=f g=h\"i j='k' l=`m`>");
        let div = doc.find("div").unwrap();
        assert_eq!(
            div.attrs,
            vec![
                ("a".to_string(), Some("b/c".to_string())),
                ("d".to_string(), Some("e=f".to_string())),
                ("g".to_string(), Some("h\"i".to_string())),
                ("j".to_string(), Some("k".to_string())),
                ("l".to_string(), Some("`m`".to_string())),
            ]
        );
    }

    #[test]
    fn quoted_attribute_values_decode_character_references() {
        let doc = parse("<a href='/?x=1&amp;y=2' title=\"&#65;&#x42;\">");
        let a = doc.find("a").unwrap();
        assert_eq!(a.attr("href"), Some("/?x=1&y=2"));
        assert_eq!(a.attr("title"), Some("AB"));
    }

    #[test]
    fn cdata_in_html_is_a_bogus_comment_not_markup() {
        let tokens = tokenize("<![CDATA[not markup]]>");
        assert_eq!(
            tokens,
            vec![Token::Comment("[CDATA[not markup]]".to_string())]
        );
        assert_eq!(shape(&parse("<![CDATA[not markup]]>")), "");
        // Even with markup-looking bytes, no elements are created from the CDATA opener.
        let doc = parse("<![CDATA[<b>x</b>]]>");
        assert!(doc.find("b").is_none());
    }

    #[test]
    fn cdata_in_foreign_content_is_text() {
        let tokens = tokenize("<svg><![CDATA[<b>hi</b>]]></svg>");
        assert_eq!(tokens[0], start("svg"));
        assert_eq!(tokens[1], Token::Text("<b>hi</b>".to_string()));
        assert_eq!(tokens[2], Token::EndTag("svg".to_string()));
        let doc = parse("<svg><![CDATA[<b>hi</b>]]></svg>");
        let svg = doc.find("svg").unwrap();
        assert_eq!(svg.text_content(), "<b>hi</b>");
        assert!(svg.find("b").is_none());
    }

    #[test]
    fn end_tags_accept_attributes_and_case() {
        let doc = parse("<div>a</DIV id=x>b");
        assert_eq!(shape(&doc), "<div>\"a\"</div>\"b\"");
    }

    #[test]
    fn end_p_without_open_p_inserts_empty_p() {
        assert_eq!(shape(&parse("a</p>b")), "\"a\"<p></p>\"b\"");
        assert_eq!(
            shape(&parse("<div>a</p>b</div>")),
            "<div>\"a\"<p></p>\"b\"</div>"
        );
    }

    #[test]
    fn end_br_is_treated_as_br_start_tag() {
        assert_eq!(shape(&parse("a</br>b")), "\"a\"<br>\"b\"");
    }

    #[test]
    fn stray_end_tags_are_ignored() {
        assert_eq!(shape(&parse("a</span></div>b")), "\"ab\"");
    }

    #[test]
    fn end_tag_scope_respects_table_and_list_boundaries() {
        let table_doc = parse("<div><table><tr><td>x</div>y</table></div>");
        assert_eq!(
            shape(&table_doc),
            "<div><table><tbody><tr><td>\"xy\"</td></tr></tbody></table></div>"
        );
        let list_doc = parse("<li>a<ul>x</li>b</ul>");
        assert_eq!(shape(&list_doc), "<li>\"a\"<ul>\"xb\"</ul></li>");
    }

    #[test]
    fn p_is_closed_by_block_level_start_tags() {
        for tag in [
            "dir", "dd", "dt", "summary", "center", "details", "dialog", "listing", "xmp",
        ] {
            let html = format!("<p>a<{tag}>b</{tag}>");
            let expected = if tag == "xmp" {
                format!("<p>\"a\"</p><xmp>\"b\"</xmp>")
            } else {
                format!("<p>\"a\"</p><{tag}>\"b\"</{tag}>")
            };
            assert_eq!(shape(&parse(&html)), expected, "tag {tag}");
        }
    }

    #[test]
    fn li_dt_dd_option_optgroup_rt_rp_implicit_closes() {
        assert_eq!(
            shape(&parse("<ul><li>one<li>two</ul><ol><li>three</ol>")),
            "<ul><li>\"one\"</li><li>\"two\"</li></ul><ol><li>\"three\"</li></ol>"
        );
        assert_eq!(
            shape(&parse("<dl><dt>A<dd>B<dt>C</dl>")),
            "<dl><dt>\"A\"</dt><dd>\"B\"</dd><dt>\"C\"</dt></dl>"
        );
        assert_eq!(
            shape(&parse(
                "<select><option>A<option>B<optgroup label=g><option>C</select>"
            )),
            "<select><option>\"A\"</option><option>\"B\"</option><optgroup label=\"g\"><option>\"C\"</option></optgroup></select>"
        );
        assert_eq!(
            shape(&parse("<ruby>a<rt>1<rt>2<rp>p</ruby>")),
            "<ruby>\"a\"<rt>\"1\"</rt><rt>\"2\"</rt><rp>\"p\"</rp></ruby>"
        );
    }

    #[test]
    fn table_sections_implicitly_close_without_tbody() {
        assert_eq!(
            shape(&parse(
                "<table><thead><tr><th>H<tbody><tr><td>D<tfoot><tr><td>F</table>"
            )),
            "<table><thead><tr><th>\"H\"</th></tr></thead><tbody><tr><td>\"D\"</td></tr></tbody><tfoot><tr><td>\"F\"</td></tr></tfoot></table>"
        );
        let doc = parse("<table><tr><td>A<td>B<tr><td>C<td>D</table>");
        let table = doc.find("table").unwrap();
        let tbody = table.elements().find(|e| e.name == "tbody").unwrap();
        assert_eq!(tbody.elements().filter(|e| e.name == "tr").count(), 2);
    }

    #[test]
    fn a_button_and_nobr_starts_close_existing_instances() {
        assert_eq!(
            shape(&parse("<a href=1>one<a href=2>two</a>three")),
            "<a href=\"1\">\"one\"</a><a href=\"2\">\"two\"</a>\"three\""
        );
        assert_eq!(
            shape(&parse("<button>one<button>two</button>three")),
            "<button>\"one\"</button><button>\"two\"</button>\"three\""
        );
        assert_eq!(
            shape(&parse("<nobr>one<nobr>two</nobr>three")),
            "<nobr>\"one\"</nobr><nobr>\"two\"</nobr>\"three\""
        );
    }

    #[test]
    fn pre_listing_textarea_strip_single_leading_newline() {
        let pre = parse("<pre>\nhello</pre>");
        assert_eq!(pre.find("pre").unwrap().text_content(), "hello");
        let pre2 = parse("<pre>\n\nkeep</pre>");
        assert_eq!(pre2.find("pre").unwrap().text_content(), "\nkeep");
        let listing = parse("<listing>\ncode</listing>");
        assert_eq!(listing.find("listing").unwrap().text_content(), "code");
        let textarea = parse("<textarea>\nhi &amp; bye</textarea>");
        assert_eq!(
            textarea.find("textarea").unwrap().text_content(),
            "hi & bye"
        );
        // A newline after a child element is not immediately after the start tag.
        let span_doc = parse("<pre><span>\nx</span></pre>");
        assert_eq!(
            span_doc.find("pre").unwrap().find("span").unwrap().text_content(),
            "\nx"
        );
    }

    #[test]
    fn image_start_tag_is_treated_as_img() {
        let doc = parse("<image src='a.png'>");
        assert!(doc.find("image").is_none());
        let img = doc.find("img").unwrap();
        assert_eq!(img.attr("src"), Some("a.png"));
        assert_eq!(shape(&doc), "<img src=\"a.png\">");
    }

    #[test]
    fn foster_parents_text_and_inline_elements_before_table() {
        assert_eq!(
            shape(&parse("<div><table>hello<tr><td>x</td></tr></table></div>")),
            "<div>\"hello\"<table><tbody><tr><td>\"x\"</td></tr></tbody></table></div>"
        );
        assert_eq!(
            shape(&parse("<table><b>bold</b><span>s</span><tr><td>x</table>")),
            "<b>\"bold\"</b><span>\"s\"</span><table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><tr>row<td>x</table>")),
            "\"row\"<table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><span>bold<tr><td>x</table>")),
            "<span>\"bold\"</span><table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        // Active formatting markers: the open <b> before the table is not
        // reconstructed inside a table cell (the cell pushes a marker), and
        // the fostered row does not swallow the table.
        assert_eq!(
            shape(&parse("<table><b>bold<tr><td>x</table>")),
            "<b>\"bold\"</b><table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn whitespace_text_directly_in_table_stays_in_table() {
        let doc = parse("<table> \n <tr><td>x</table>");
        let table = doc.find("table").unwrap();
        assert!(matches!(table.children.first(), Some(Node::Text(t)) if t == " \n "));
        assert_eq!(table.find("td").unwrap().text_content(), "x");
    }

    #[test]
    fn doctype_comments_and_template_are_robust() {
        let tokens = tokenize("<!doctype html><!-- note --><template><div>x</div></template>");
        assert_eq!(tokens[0], Token::Doctype("doctype html".to_string()));
        assert_eq!(tokens[1], Token::Comment(" note ".to_string()));
        assert_eq!(tokens[2], start("template"));
        let doc = parse("<!DOCTYPE html><!-- note --><template><div>x</div></template>");
        assert_eq!(doc.find("template").unwrap().find("div").unwrap().text_content(), "x");
    }

    #[test]
    fn formatting_reconstruction_and_adoption_basics() {
        assert_eq!(
            shape(&parse("<b>1<i>2</b>3")),
            "<b>\"1\"<i>\"2\"</i></b><i>\"3\"</i>"
        );
        let doc = parse("<div><b>bold<i>both</b>still i</div>");
        let div = doc.find("div").unwrap();
        assert_eq!(div.text_content(), "boldbothstill i");
        let b = div.elements().next().unwrap();
        assert_eq!(b.text_content(), "boldboth");
        let reopened = div.elements().nth(1).unwrap();
        assert_eq!(reopened.name, "i");
        assert_eq!(reopened.text_content(), "still i");
    }

    #[test]
    fn deep_nesting_and_large_text_do_not_overflow() {
        let depth = 50_000;
        let mut html = String::with_capacity(depth * 11 + 20);
        for _ in 0..depth {
            html.push_str("<div>");
        }
        html.push_str("deep");
        for _ in 0..depth {
            html.push_str("</div>");
        }
        let doc = parse(&html);
        let mut node: &Element = &doc;
        let mut seen = 0usize;
        loop {
            let next = node.children.iter().find_map(|n| match n {
                Node::Element(e) => Some(e),
                Node::Text(_) => None,
            });
            match next {
                Some(child) => {
                    seen += 1;
                    node = child;
                }
                None => break,
            }
        }
        assert_eq!(seen, depth);
        assert_eq!(node.text_content(), "deep");

        let long_text = "a".repeat(1_000_000);
        let parsed = parse(&long_text);
        assert_eq!(parsed.text_content().len(), 1_000_000);
    }

    // ---- Serialization tests ------------------------------------------------

    #[test]
    fn serialize_round_trips_basic_document() {
        let html = "<!DOCTYPE html><!-- ignored --><html><head><title>A &amp; B &lt; C</title></head><body><div id=\"main\" data-x='say \"hi\" &amp; <bye>' hidden><p>One &lt;b&gt; &amp; two<br>three<img src=\"a.png\" alt=\"x &amp; y\"></p><input disabled value=\"\"></div></body></html>";
        let doc = parse(html);
        let out = serialize_document(&doc);
        assert!(!out.contains("<!DOCTYPE"), "doctype is not represented: {out}");
        assert!(!out.contains("<!--"), "comments are not represented: {out}");
        assert!(out.contains("<br>"), "{out}");
        assert!(out.contains("<img src=\"a.png\" alt=\"x &amp; y\">"), "{out}");
        assert!(out.contains("<input disabled value=\"\">"), "{out}");
        assert!(!out.contains("</br>") && !out.contains("</img>") && !out.contains("</input>"));
        assert!(
            out.contains("data-x=\"say &quot;hi&quot; &amp; &lt;bye>\""),
            "{out}"
        );
        assert!(out.contains("One &lt;b&gt; &amp; two"), "{out}");
        assert!(out.contains("<title>A &amp; B &lt; C</title>"), "{out}");
        let reparsed = parse(&out);
        assert_eq!(reparsed, doc);
        assert_eq!(shape(&reparsed), shape(&doc));
    }

    #[test]
    fn serialize_preserves_raw_script_and_style_content() {
        let html = "<script>if (a < b && c > d) { document.write(\"</div> &amp;\"); }</script><style>.a > .b { content: \"<x>&amp;\"; } /* </notstyle> */</style><xmp>a &amp; <b></xmp><iframe>if (x < y &amp; z)</iframe><noscript><b>plain</b></noscript>";
        let doc = parse(html);
        let out = serialize_document(&doc);
        assert!(
            out.contains("<script>if (a < b && c > d) { document.write(\"</div> &amp;\"); }</script>"),
            "{out}"
        );
        assert!(
            out.contains(
                "<style>.a > .b { content: \"<x>&amp;\"; } /* </notstyle> */</style>"
            ),
            "{out}"
        );
        assert!(out.contains("<xmp>a &amp; <b></xmp>"), "{out}");
        assert!(out.contains("<iframe>if (x < y &amp; z)</iframe>"), "{out}");
        assert!(out.contains("<noscript><b>plain</b></noscript>"), "{out}");
        assert_eq!(parse(&out), doc);
    }

    #[test]
    fn serialize_escapes_rcdata_title_and_textarea_but_not_plaintext() {
        let html = "<title>a &amp; b &lt; c</title><textarea>x &lt; y &amp; z</textarea><plaintext>raw &amp; <b></plaintext>";
        let doc = parse(html);
        let out = serialize_document(&doc);
        assert_eq!(
            out,
            "<title>a &amp; b &lt; c</title><textarea>x &lt; y &amp; z</textarea><plaintext>raw &amp; <b></plaintext>"
        );
        assert_eq!(parse(&out), doc);
    }

    #[test]
    fn serialize_does_not_double_escape_and_formats_attributes() {
        let doc = parse(
            "<p title='a &amp;amp; b &quot;q&quot; &lt;x&gt;' data-empty='' checked id=z>&amp;lt; &lt;tag&gt; &amp;</p><hr>",
        );
        let out = serialize_document(&doc);
        assert_eq!(
            out,
            "<p title=\"a &amp;amp; b &quot;q&quot; &lt;x>\" data-empty=\"\" checked id=\"z\">&amp;lt; &lt;tag&gt; &amp;</p><hr>"
        );
        assert_eq!(parse(&out), doc);
    }

    #[test]
    fn serialize_round_trips_foreign_content() {
        let doc = parse(
            "<svg viewBox=\"0 0 1 1\"><path d=\"M0\"/><rect/><g><line/></g></svg><math><mi>x</mi></math>",
        );
        let out = serialize_document(&doc);
        assert_eq!(
            out,
            "<svg viewbox=\"0 0 1 1\"><path d=\"M0\"></path><rect></rect><g><line></line></g></svg><math><mi>x</mi></math>"
        );
        assert_eq!(parse(&out), doc);
    }

    #[test]
    fn parses_simple_sizes_vw_px_and_falls_back() {
        assert_eq!(parse_sizes_width("100vw", 1280.0), 1280.0);
        assert_eq!(parse_sizes_width("50vw", 1280.0), 640.0);
        assert_eq!(parse_sizes_width("300px", 1280.0), 300.0);
        // Media conditions are ignored; the value after the condition is used.
        assert_eq!(
            parse_sizes_width("(max-width: 600px) 100vw, 50vw", 1280.0),
            1280.0
        );
        assert_eq!(
            parse_sizes_width("(min-width: 900px) 50vw, 100vw", 1000.0),
            500.0
        );
        // calc() is unsupported, so fall back to 100vw.
        assert_eq!(parse_sizes_width("calc(100vw - 20px)", 1280.0), 1280.0);
        assert_eq!(parse_sizes_width("", 1280.0), 1280.0);
        assert_eq!(parse_sizes_width("bogus", 900.0), 900.0);
    }

    #[test]
    fn selects_srcset_density_candidates() {
        let srcset = "a.png 1x, b.png 2x";
        assert_eq!(
            select_srcset_candidate(srcset, None, 1280.0, 1.0),
            Some("a.png".to_string())
        );
        assert_eq!(
            select_srcset_candidate(srcset, None, 1280.0, 2.0),
            Some("b.png".to_string())
        );
        // Above every density: fall back to the largest.
        assert_eq!(
            select_srcset_candidate(srcset, None, 1280.0, 3.0),
            Some("b.png".to_string())
        );
        // Only the 2x candidate: still use it at DPR 1 rather than nothing.
        assert_eq!(
            select_srcset_candidate("only.png 2x", None, 1280.0, 1.0),
            Some("only.png".to_string())
        );
        // Missing descriptor defaults to 1x.
        assert_eq!(
            select_srcset_candidate("a.png, b.png 2x", None, 1280.0, 1.0),
            Some("a.png".to_string())
        );
        assert_eq!(select_srcset_candidate("  ", None, 1280.0, 1.0), None);
    }

    #[test]
    fn selects_srcset_width_candidates_against_sizes() {
        let srcset = "small.png 640w, mid.png 1280w, large.png 2560w";
        // Default sizes is 100vw (1280) at DPR 1.
        assert_eq!(
            select_srcset_candidate(srcset, None, 1280.0, 1.0),
            Some("mid.png".to_string())
        );
        assert_eq!(
            select_srcset_candidate(srcset, Some("50vw"), 1280.0, 1.0),
            Some("small.png".to_string())
        );
        assert_eq!(
            select_srcset_candidate(srcset, Some("300px"), 1280.0, 1.0),
            Some("small.png".to_string())
        );
        // DPR 2 on a 50vw layout (640 CSS px) needs 1280 device px.
        assert_eq!(
            select_srcset_candidate(srcset, Some("50vw"), 1280.0, 2.0),
            Some("mid.png".to_string())
        );
        // Need wider than every candidate: fall back to the largest.
        assert_eq!(
            select_srcset_candidate(srcset, Some("4000px"), 1280.0, 1.0),
            Some("large.png".to_string())
        );
        // No candidate large enough: largest wins.
        assert_eq!(
            select_srcset_candidate("s.png 320w, m.png 640w", Some("1000px"), 1280.0, 1.0),
            Some("m.png".to_string())
        );
        assert_eq!(select_srcset_candidate("", None, 1280.0, 1.0), None);
    }

    #[test]
    fn srcset_parser_handles_whitespace_and_skips_data_uris() {
        assert_eq!(
            select_srcset_candidate("a.png 1x,\n  b.png 2x", None, 1280.0, 2.0),
            Some("b.png".to_string())
        );
        // Commas inside a data: URI must not split the candidate; data: URLs
        // are skipped as srcset choices.
        let with_data = "data:image/png;base64,AA,BB 1x, real.png 2x";
        assert_eq!(
            select_srcset_candidate(with_data, None, 1280.0, 1.0),
            Some("real.png".to_string())
        );
        assert_eq!(
            select_srcset_candidate("data:image/png;base64,AA,BB 1x", None, 1280.0, 1.0),
            None
        );
    }

    #[test]
    fn picture_prefers_supported_sources_in_order() {
        let mut doc = parse(
            r#"<picture>
                <source type="image/avif" srcset="hero.avif 1x">
                <source type="image/webp" srcset="hero-640.webp 640w, hero-1280.webp 1280w" sizes="100vw">
                <source type="image/jpeg" srcset="never.jpg 1x">
                <img src="fallback.jpg" alt="hero">
            </picture>"#,
        );
        resolve_responsive_images(&mut doc);
        let img = doc.find("img").unwrap();
        assert_eq!(img.attr("src"), Some("hero-1280.webp"));
        assert_eq!(img.attr("alt"), Some("hero"));
        assert_eq!(img.attr("srcset"), None);
        // Sources keep their attributes untouched.
        let sources: Vec<&Element> = doc
            .find("picture")
            .unwrap()
            .elements()
            .filter(|e| e.name == "source")
            .collect();
        assert_eq!(sources.len(), 3);
        assert_eq!(
            sources[1].attr("srcset"),
            Some("hero-640.webp 640w, hero-1280.webp 1280w")
        );
    }

    #[test]
    fn picture_source_type_filter_data_srcset_and_img_fallback() {
        // Unsupported AVIF source is skipped; data-srcset on a source works.
        let mut doc = parse(
            r#"<picture>
                <source type="image/avif" srcset="a.avif 1x">
                <source type="image/webp; codecs=vp8" data-srcset="lazy.webp 1x, lazy2.webp 2x">
                <img src="fallback.jpg">
            </picture>"#,
        );
        resolve_responsive_images(&mut doc);
        assert_eq!(doc.find("img").unwrap().attr("src"), Some("lazy.webp"));

        // First supported source has only an unusable data: candidate, so the
        // img's own srcset wins over its src fallback.
        let mut doc = parse(
            r#"<picture>
                <source type="image/avif" srcset="a.avif 1x">
                <source type="image/webp" srcset="data:image/webp;base64,AA 1x">
                <img src="fallback.jpg" srcset="own.png 1x, own@2x.png 2x">
            </picture>"#,
        );
        resolve_responsive_images(&mut doc);
        assert_eq!(doc.find("img").unwrap().attr("src"), Some("own.png"));

        // Only unsupported sources: keep the img's own src untouched.
        let mut doc = parse(
            r#"<picture><source type="image/avif" srcset="a.avif"><img src="fallback.jpg"></picture>"#,
        );
        resolve_responsive_images(&mut doc);
        assert_eq!(doc.find("img").unwrap().attr("src"), Some("fallback.jpg"));
    }

    #[test]
    fn lazy_image_attributes_replace_empty_or_placeholder_src() {
        let mut doc = parse(
            r#"<body>
                <img src="" data-src="lazy1.jpg">
                <img data-original="lazy2.jpg">
                <img src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7" data-src="lazy3.jpg">
                <img src="" data-srcset="lazy4.png 1x, lazy4@2x.png 2x">
                <img src="small.jpg" data-srcset="lazy5.png 1x, lazy5@2x.png 2x">
                <img src="data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'/%3E" data-lazy-src="lazy6.jpg">
            </body>"#,
        );
        resolve_responsive_images(&mut doc);
        let imgs: Vec<&Element> = doc.find("body").unwrap().elements().collect();
        let srcs: Vec<Option<&str>> = imgs.iter().map(|img| img.attr("src")).collect();
        assert_eq!(
            srcs,
            vec![
                Some("lazy1.jpg"),
                Some("lazy2.jpg"),
                Some("lazy3.jpg"),
                Some("lazy4.png"),
                Some("lazy5.png"),
                Some("lazy6.jpg"),
            ]
        );
        assert_eq!(imgs[0].attr("data-src"), Some("lazy1.jpg"));
        assert_eq!(imgs[2].attr("data-src"), Some("lazy3.jpg"));
    }

    #[test]
    fn normal_images_are_left_untouched() {
        let html = r#"<img src="normal.png" alt="x"><img src="real.jpg" data-src="ignored.jpg"><img src="//cdn.example.com/a.png">"#;
        let original = parse(html);
        let mut resolved = original.clone();
        resolve_responsive_images(&mut resolved);
        assert_eq!(resolved, original);
    }

    #[test]
    fn srcset_overrides_real_src_at_dpr_one_and_two() {
        let html = r#"<img src="fallback.png" srcset="a.png 1x, b.png 2x" sizes="100vw">"#;
        let mut one = parse(html);
        resolve_responsive_images_with_viewport(&mut one, 1280.0, 1.0);
        assert_eq!(one.find("img").unwrap().attr("src"), Some("a.png"));
        let mut two = parse(html);
        resolve_responsive_images_with_viewport(&mut two, 1280.0, 2.0);
        assert_eq!(two.find("img").unwrap().attr("src"), Some("b.png"));
        // Original srcset/sizes attributes are preserved for the browser JS.
        assert_eq!(
            two.find("img").unwrap().attr("srcset"),
            Some("a.png 1x, b.png 2x")
        );
    }

    #[test]
    fn serialize_round_trips_picture_and_source_markup_after_resolution() {
        let html = r#"<picture><source type="image/webp" srcset="a.webp 640w, b.webp 1280w" sizes="50vw"><source type="image/avif" srcset="c.avif"><img src="fallback.jpg" alt="x"></picture>"#;
        let doc = parse(html);
        let out = serialize_document(&doc);
        assert_eq!(
            out,
            r#"<picture><source type="image/webp" srcset="a.webp 640w, b.webp 1280w" sizes="50vw"><source type="image/avif" srcset="c.avif"><img src="fallback.jpg" alt="x"></picture>"#
        );
        assert_eq!(parse(&out), doc);

        let mut resolved = doc.clone();
        resolve_responsive_images(&mut resolved);
        let out = serialize_document(&resolved);
        // 50vw * 1280 = 640 needed -> 640w candidate.
        assert!(
            out.contains("<img src=\"a.webp\" alt=\"x\">"),
            "unexpected serialization: {out}"
        );
        assert!(
            out.contains("<source type=\"image/webp\" srcset=\"a.webp 640w, b.webp 1280w\" sizes=\"50vw\">"),
            "picture/source markup was not preserved: {out}"
        );
        assert!(
            out.contains("<source type=\"image/avif\" srcset=\"c.avif\">"),
            "{out}"
        );
        assert_eq!(parse(&out), resolved);
    }
    // ---- HTML5 tokenizer/tree-builder conformance (expanded) ----------------

    #[test]
    fn character_references_longest_match_in_text_and_attribute() {
        // In text, legacy references match as a longest prefix even when more
        // alphanumerics follow (`&ampersand;` -> `&ersand;`).
        assert_eq!(
            parse("&ampersand; &notit; &notin; &not &larr; &fjlig; &bne;").text_content(),
            "&ersand; ¬it; ∉ ¬ ← fj =\u{20e5}"
        );
        // In attributes, legacy references without `;` followed by `=` or an
        // alphanumeric are left literal (historical HTML5 quirk).
        let doc = parse(
            "<div title=\"&ampersand; &amp=1 &ampx &notit; &notin; &copy;\">",
        );
        assert_eq!(
            doc.find("div").unwrap().attr("title"),
            Some("&ampersand; &amp=1 &ampx &notit; ∉ ©")
        );
        // Case sensitivity and semicolon requirement for non-legacy names.
        assert_eq!(
            decode_entities("&Amp; &AMP; &apos; &apos &CounterClockwiseContourIntegral;"),
            "&Amp; & ' &apos ∳"
        );
    }

    #[test]
    fn numeric_character_reference_edge_cases() {
        assert_eq!(
            parse(
                "&#x; &#; &#xg; &#x0; &#x81; &#x9F; &#xD800; &#x110000; \
                 &#999999999999; &#x00000000000065; &#X42; &#x1f600"
            )
            .text_content(),
            "&#x; &#; &#xg; \u{FFFD} \u{81} Ÿ \u{FFFD} \u{FFFD} \u{FFFD} e B 😀"
        );
        let doc = parse("<div a=\"&#x1F600\" b=&#128 c=&#x110000 d=&#65></div>");
        let div = doc.find("div").unwrap();
        assert_eq!(div.attr("a"), Some("😀"));
        assert_eq!(div.attr("b"), Some("€"));
        assert_eq!(div.attr("c"), Some("\u{FFFD}"));
        assert_eq!(div.attr("d"), Some("A"));
    }

    #[test]
    fn entity_table_multi_codepoint_and_common_html5_names() {
        assert_eq!(
            decode_entities(
                "&fjlig; &bne; &bnequiv; &ThinSpace; &ZeroWidthSpace; &NoBreak; &acE;"
            ),
            "fj =\u{20e5} ≡\u{20e5} \u{2009} \u{200b} \u{2060} ∾\u{333}"
        );
    }

    #[test]
    fn null_cr_preprocessing_reaches_comments_raw_and_doctype() {
        let tokens = tokenize(
            "a\r\nb\rc\0d<!--x\r\ny\0--><script>p\r\nq\0</script><title>r\r\0</title><!DOCTYPE html\r\n>",
        );
        assert_eq!(tokens[0], Token::Text("a\nb\nc\u{FFFD}d".to_string()));
        assert_eq!(tokens[1], Token::Comment("x\ny\u{FFFD}".to_string()));
        assert_eq!(tokens[2], start("script"));
        assert_eq!(tokens[3], Token::Text("p\nq\u{FFFD}".to_string()));
        assert_eq!(tokens[4], Token::EndTag("script".to_string()));
        assert_eq!(tokens[5], start("title"));
        assert_eq!(tokens[6], Token::Text("r\n\u{FFFD}".to_string()));
        assert_eq!(tokens[7], Token::EndTag("title".to_string()));
        assert_eq!(tokens[8], Token::Doctype("DOCTYPE html".to_string()));
    }

    #[test]
    fn bogus_comments_doctype_quotes_and_incomplete_tags() {
        let tokens = tokenize("</ foo></3></ ?><!DOCTYPE html PUBLIC \"a>b\" 'c>d'><!DOCTYPEhtml>");
        assert_eq!(
            tokens,
            vec![
                Token::Comment(" foo".to_string()),
                Token::Comment("3".to_string()),
                Token::Comment(" ?".to_string()),
                Token::Doctype("DOCTYPE html PUBLIC \"a>b\" 'c>d'".to_string()),
                Token::Comment("DOCTYPEhtml".to_string()),
            ]
        );
        assert_eq!(tokenize("</>"), Vec::<Token>::new());
        assert_eq!(tokenize("</"), vec![Token::Text("</".to_string())]);
        assert_eq!(
            tokenize("<!doctype html>"),
            vec![Token::Doctype("doctype html".to_string())]
        );
        assert_eq!(tokenize("<!foo"), vec![Token::Comment("foo".to_string())]);
        assert_eq!(tokenize("<?"), vec![Token::Comment("?".to_string())]);
    }

    #[test]
    fn comment_abrupt_and_bang_endings() {
        assert_eq!(
            tokenize("<!--><!---><!--x--!><!--y"),
            vec![
                Token::Comment(String::new()),
                Token::Comment(String::new()),
                Token::Comment("x".to_string()),
                Token::Comment("y".to_string()),
            ]
        );
    }

    #[test]
    fn incomplete_start_and_end_tags_at_eof_are_dropped() {
        assert_eq!(tokenize("<div"), Vec::<Token>::new());
        assert_eq!(tokenize("<div a=\"x"), Vec::<Token>::new());
        assert_eq!(tokenize("<div a=b"), Vec::<Token>::new());
        assert_eq!(tokenize("</div"), Vec::<Token>::new());
        assert_eq!(
            tokenize("<script>abc</script"),
            vec![
                start("script"),
                Token::Text("abc".to_string()),
            ]
        );
    }

    #[test]
    fn attribute_parsing_quoted_unquoted_and_missing_values() {
        let tokens = tokenize("<div =x a=\"1\"b=\"2\" c=d e=f/>");
        assert_eq!(
            tokens[0],
            Token::StartTag(Tag {
                name: "div".to_string(),
                attrs: vec![
                    ("=x".to_string(), None),
                    ("a".to_string(), Some("1".to_string())),
                    ("b".to_string(), Some("2".to_string())),
                    ("c".to_string(), Some("d".to_string())),
                    ("e".to_string(), Some("f/".to_string())),
                ],
                self_closing: false,
            })
        );
        // Whitespace after `=` is skipped, so an unquoted value can start
        // with `=`; `=>` gives an empty value.
        assert_eq!(
            tokenize("<div a= b==c>")[0],
            Token::StartTag(Tag {
                name: "div".to_string(),
                attrs: vec![("a".to_string(), Some("b==c".to_string()))],
                self_closing: false,
            })
        );
        assert_eq!(
            tokenize("<div a=>")[0],
            Token::StartTag(Tag {
                name: "div".to_string(),
                attrs: vec![("a".to_string(), Some("".to_string()))],
                self_closing: false,
            })
        );
        // Unquoted values may contain quotes, equals, backticks and `<`.
        let doc = parse("<div a=x\"y b=x'y c=x`y d=x=y e=x<y>");
        assert_eq!(
            doc.find("div").unwrap().attrs,
            vec![
                ("a".to_string(), Some("x\"y".to_string())),
                ("b".to_string(), Some("x'y".to_string())),
                ("c".to_string(), Some("x`y".to_string())),
                ("d".to_string(), Some("x=y".to_string())),
                ("e".to_string(), Some("x<y".to_string())),
            ]
        );
    }

    #[test]
    fn duplicate_attributes_keep_first_after_decoding() {
        let doc = parse("<div title=one title=two data-x='&amp;' DATA-X='b'>");
        let div = doc.find("div").unwrap();
        assert_eq!(
            div.attrs,
            vec![
                ("title".to_string(), Some("one".to_string())),
                ("data-x".to_string(), Some("&".to_string())),
            ]
        );
    }

    #[test]
    fn raw_rcdata_end_tags_accept_attributes_and_quotes() {
        assert_eq!(
            tokenize("<title>x</title a=\"b>c\">y"),
            vec![
                start("title"),
                Token::Text("x".to_string()),
                Token::EndTag("title".to_string()),
                Token::Text("y".to_string()),
            ]
        );
        assert_eq!(
            tokenize("<script>a</script x='>'>b"),
            vec![
                start("script"),
                Token::Text("a".to_string()),
                Token::EndTag("script".to_string()),
                Token::Text("b".to_string()),
            ]
        );
        assert_eq!(
            tokenize("<textarea>x</textarea/>y"),
            vec![
                start("textarea"),
                Token::Text("x".to_string()),
                Token::EndTag("textarea".to_string()),
                Token::Text("y".to_string()),
            ]
        );
    }

    #[test]
    fn script_escaped_and_double_escaped_states() {
        let tokens = tokenize("<script><!--<script></script>-->x</script>after");
        assert_eq!(tokens[0], start("script"));
        assert_eq!(
            tokens[1],
            Token::Text("<!--<script></script>-->x".to_string())
        );
        assert_eq!(tokens[2], Token::EndTag("script".to_string()));
        assert_eq!(tokens[3], Token::Text("after".to_string()));

        // In escaped (not double-escaped) state an end tag still closes.
        let tokens = tokenize("<script><!-- </script> -->after");
        assert_eq!(tokens[1], Token::Text("<!-- ".to_string()));
        assert_eq!(tokens[2], Token::EndTag("script".to_string()));
        assert_eq!(tokens[3], Token::Text(" -->after".to_string()));

        // Double escaped end tag returns to escaped, not to data.
        let tokens = tokenize("<script><!--<script></script>x</script>y");
        assert_eq!(tokens[1], Token::Text("<!--<script></script>x".to_string()));
        assert_eq!(tokens[2], Token::EndTag("script".to_string()));
        assert_eq!(tokens[3], Token::Text("y".to_string()));
    }

    #[test]
    fn unterminated_raw_text_and_partial_end_tag_at_eof() {
        assert_eq!(
            tokenize("<textarea>x &amp;"),
            vec![
                start("textarea"),
                Token::Text("x &".to_string()),
            ]
        );
        assert_eq!(
            tokenize("<script>abc</script"),
            vec![start("script"), Token::Text("abc".to_string())]
        );
    }

    #[test]
    fn cdata_in_html_foreign_and_integration_points() {
        assert_eq!(
            tokenize("<svg><foreignObject><div><![CDATA[x]]></div></foreignObject></svg>"),
            vec![
                start("svg"),
                start("foreignobject"),
                start("div"),
                Token::Comment("[CDATA[x]]".to_string()),
                Token::EndTag("div".to_string()),
                Token::EndTag("foreignobject".to_string()),
                Token::EndTag("svg".to_string()),
            ]
        );
        // Directly inside foreignObject (SVG namespace) CDATA is text.
        let doc = parse("<svg><foreignObject><![CDATA[<b>hi</b>]]></foreignObject></svg>");
        assert_eq!(
            shape(&doc),
            "<svg><foreignObject>\"<b>hi</b>\"</foreignObject></svg>"
        );
        let tokens = tokenize("<svg><![CDATA[<b>hi</b>]]></svg>");
        assert_eq!(tokens[1], Token::Text("<b>hi</b>".to_string()));
    }

    #[test]
    fn self_closing_script_style_and_foreign_elements() {
        // `/` is ignored on HTML non-void elements, including raw text ones.
        assert_eq!(
            shape(&parse("<script/>alert(1)</script><p>x</p>")),
            "<script>\"alert(1)\"</script><p>\"x\"</p>"
        );
        assert_eq!(
            shape(&parse("<svg><path/><rect/><g/></svg>")),
            "<svg><path></path><rect></rect><g></g></svg>"
        );
    }

    #[test]
    fn table_implicit_tbody_and_stray_td() {
        assert_eq!(
            shape(&parse("<table><td>x</table>")),
            "<table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><tbody><td>x</table>")),
            "<table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><tr><td>a</td></tr><tr><td>b</td></tr></table>")),
            "<table><tbody><tr><td>\"a\"</td></tr><tr><td>\"b\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn table_section_switching_closes_previous_section() {
        assert_eq!(
            shape(&parse(
                "<table><thead><tr><th>H<tbody><tr><td>D<tfoot><tr><td>F</table>"
            )),
            "<table><thead><tr><th>\"H\"</th></tr></thead><tbody><tr><td>\"D\"</td></tr></tbody><tfoot><tr><td>\"F\"</td></tr></tfoot></table>"
        );
        // Starting a new section closes the old one even when names differ.
        assert_eq!(
            shape(&parse("<table><thead><tr><th>H<tr><td>D</table>")),
            "<table><thead><tr><th>\"H\"</th></tr><tr><td>\"D\"</td></tr></thead></table>"
        );
    }

    #[test]
    fn table_foster_parenting_preserves_order() {
        assert_eq!(
            shape(&parse("<table><b>bold</b><span>s</span><tr><td>x</table>")),
            "<b>\"bold\"</b><span>\"s\"</span><table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><tr><div>x</div><td>y</table>")),
            "<div>\"x\"</div><table><tbody><tr><td>\"y\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><br><tr><td>x</table>")),
            "<br><table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table></p><tr><td>x</table>")),
            "<p></p><table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn table_foster_parenting_in_rows_and_whitespace() {
        // Whitespace directly in table/row stays in place.
        assert_eq!(
            shape(&parse("<table>  <tr><td>x</table>")),
            "<table>\"  \"<tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><tr>  <td>x</table>")),
            "<table><tbody><tr>\"  \"<td>\"x\"</td></tr></tbody></table>"
        );
        // Non-whitespace after a row is fostered before the table.
        assert_eq!(
            shape(&parse("<table><tr><td>a</td></tr>  text</table>")),
            "\"  text\"<table><tbody><tr><td>\"a\"</td></tr></tbody></table>"
        );
        // Fostered text preserves order before the table.
        assert_eq!(
            shape(&parse("<div><table>hello<tr><td>x</td></tr></table></div>")),
            "<div>\"hello\"<table><tbody><tr><td>\"x\"</td></tr></tbody></table></div>"
        );
    }

    #[test]
    fn table_colgroup_and_col_implicit_handling() {
        assert_eq!(
            shape(&parse("<table><col><tr><td>x</table>")),
            "<table><colgroup><col></colgroup><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><colgroup><col><col><tr><td>x</table>")),
            "<table><colgroup><col><col></colgroup><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        // Non-whitespace text in a column group closes it and is fostered.
        assert_eq!(
            shape(&parse("<table><colgroup>abc<tr><td>x</table>")),
            "\"abc\"<table><colgroup></colgroup><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn table_caption_closes_and_reopens() {
        assert_eq!(
            shape(&parse("<table><caption>c1<caption>c2<tr><td>x</table>")),
            "<table><caption>\"c1\"</caption><caption>\"c2\"</caption><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><caption><div>x</div><tr><td>y</table>")),
            "<table><caption><div>\"x\"</div></caption><tbody><tr><td>\"y\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn table_cell_and_caption_formatting_markers() {
        assert_eq!(
            shape(&parse("<table><tr><td><b>x</td><td>y</table>")),
            "<table><tbody><tr><td><b>\"x\"</b></td><td>\"y\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><caption><b>x</caption><tr><td>y</table>")),
            "<table><caption><b>\"x\"</b></caption><tbody><tr><td>\"y\"</td></tr></tbody></table>"
        );
        // A formatting element opened before a table is not reconstructed in
        // cells because cells insert active-formatting markers.
        assert_eq!(
            shape(&parse("<table><b>bold<tr><td>x</table>")),
            "<b>\"bold\"</b><table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn stray_table_structure_tags_in_body_are_created() {
        assert_eq!(
            shape(&parse("<td>x</td><tr><td>y")),
            "<td>\"x\"</td><tr><td>\"y\"</td></tr>"
        );
        assert_eq!(
            shape(&parse("<caption>x</caption><colgroup><col>")),
            "<caption>\"x\"</caption><colgroup><col></colgroup>"
        );
        // A lone <th> in body remains available to selectors/layout (used by
        // legacy pages and the UA stylesheet tests).
        assert_eq!(shape(&parse("<body><th>H</th></body>")), "<body><th>\"H\"</th></body>");
    }

    #[test]
    fn table_end_tag_closes_open_cell_and_row() {
        assert_eq!(
            shape(&parse("<table><tr><td>a</table>b")),
            "<table><tbody><tr><td>\"a\"</td></tr></tbody></table>\"b\""
        );
        assert_eq!(
            shape(&parse("<table><tr><td>a</td></tr>text</table>")),
            "\"text\"<table><tbody><tr><td>\"a\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn table_nested_table_inside_cell() {
        assert_eq!(
            shape(&parse("<table><tr><td>a<table><tr><td>b</table>c</table>")),
            "<table><tbody><tr><td>\"a\"<table><tbody><tr><td>\"b\"</td></tr></tbody></table>\"c\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn adoption_agency_restructures_block_inside_formatting() {
        assert_eq!(
            shape(&parse("<b>1<p>2</b>3</p>")),
            "<b>\"1\"</b><p><b>\"2\"</b>\"3\"</p>"
        );
        assert_eq!(
            shape(&parse("<b>1<div>2</b>3</div>")),
            "<b>\"1\"</b><div><b>\"2\"</b>\"3\"</div>"
        );
        assert_eq!(
            shape(&parse("<p><b>1<i>2</b>3</i>4</p>")),
            "<p><b>\"1\"<i>\"2\"</i></b><i>\"3\"</i>\"4\"</p>"
        );
    }

    #[test]
    fn adoption_agency_reconstructs_cloned_formatting_elements() {
        assert_eq!(
            shape(&parse("<b id=1><i id=2><u id=3>x</b>y</i>z</u>")),
            "<b id=\"1\"><i id=\"2\"><u id=\"3\">\"x\"</u></i></b><i id=\"2\"><u id=\"3\">\"y\"</u></i><u id=\"3\">\"z\"</u>"
        );
        assert_eq!(
            shape(&parse("<div><b>1</div>2")),
            "<div><b>\"1\"</b></div><b>\"2\"</b>"
        );
        assert_eq!(
            shape(&parse("<b><div>1</b>2</div>")),
            "<b></b><div><b>\"1\"</b>\"2\"</div>"
        );
    }

    #[test]
    fn nested_anchor_adoption_closes_previous_anchor_with_b() {
        assert_eq!(
            shape(&parse("<a href=1><b>one<a href=2>two")),
            "<a href=\"1\"><b>\"one\"</b></a><b><a href=\"2\">\"two\"</a></b>"
        );
    }

    #[test]
    fn formatting_markers_object_and_template() {
        assert_eq!(
            shape(&parse("<b><object>x</object>y")),
            "<b><object>\"x\"</object>\"y\"</b>"
        );
        assert_eq!(
            shape(&parse("<object><b>x</object>y")),
            "<object><b>\"x\"</b></object>\"y\""
        );
        assert_eq!(
            shape(&parse("<b><template><i>x</template>y")),
            "<b><template><i>\"x\"</i></template>\"y\"</b>"
        );
    }

    #[test]
    fn optional_end_tags_headings_and_blocks() {
        assert_eq!(
            shape(&parse("<p>a<h1>b</h1><p>c")),
            "<p>\"a\"</p><h1>\"b\"</h1><p>\"c\"</p>"
        );
        assert_eq!(
            shape(&parse("<h1>a<h2>b")),
            "<h1>\"a\"</h1><h2>\"b\"</h2>"
        );
        assert_eq!(
            shape(&parse("<div><p>x</div>y")),
            "<div><p>\"x\"</p></div>\"y\""
        );
    }

    #[test]
    fn optional_end_tags_li_p_and_sections() {
        assert_eq!(
            shape(&parse("<ul><li><p>a<li>b</ul>")),
            "<ul><li><p>\"a\"</p></li><li>\"b\"</li></ul>"
        );
        assert_eq!(
            shape(&parse("<dl><dt>a<section><dt>b</dl>")),
            "<dl><dt>\"a\"<section><dt>\"b\"</dt></section></dt></dl>"
        );
        assert_eq!(
            shape(&parse("<div><span>x</div>y</span>")),
            "<div><span>\"x\"</span></div>\"y\""
        );
    }

    #[test]
    fn ruby_rb_rt_rp_optional_end_tags() {
        assert_eq!(
            shape(&parse("<ruby>a<rb>b<rb>c<rt>d<rt>e<rp>f<rp>g")),
            "<ruby>\"a\"<rb>\"b\"</rb><rb>\"c\"</rb><rt>\"d\"</rt><rt>\"e\"</rt><rp>\"f\"</rp><rp>\"g\"</rp></ruby>"
        );
    }

    #[test]
    fn select_ignores_markup_and_handles_hr_options() {
        assert_eq!(
            shape(&parse("<select><div>x<span>y<option>a<option>b</select>z")),
            "<select>\"xy\"<option>\"a\"</option><option>\"b\"</option></select>\"z\""
        );
        assert_eq!(
            shape(&parse("<select><option>a<hr><option>b</select>")),
            "<select><option>\"a\"</option><hr><option>\"b\"</option></select>"
        );
    }

    #[test]
    fn select_closed_by_input_and_textarea() {
        assert_eq!(
            shape(&parse("<select><option>a<input value=x>")),
            "<select><option>\"a\"</option></select><input value=\"x\">"
        );
        assert_eq!(
            shape(&parse("<select><option>a<textarea>x</textarea>y")),
            "<select><option>\"a\"</option></select><textarea>\"x\"</textarea>\"y\""
        );
    }

    #[test]
    fn select_in_table_closes_before_table_tags() {
        assert_eq!(
            shape(&parse("<table><tr><td><select><option>a<tr><td>b</table>")),
            "<table><tbody><tr><td><select><option>\"a\"</option></select></td></tr><tr><td>\"b\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><select><option>a<tr><td>b</table>")),
            "<select><option>\"a\"</option></select><table><tbody><tr><td>\"b\"</td></tr></tbody></table>"
        );
    }

    #[test]
    fn select_in_table_end_tags_close_select() {
        assert_eq!(
            shape(&parse("<table><tr><td><select><option>a</td><td>b</table>")),
            "<table><tbody><tr><td><select><option>\"a\"</option></select></td><td>\"b\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><tr><td><select><option>a</table>b")),
            "<table><tbody><tr><td><select><option>\"a\"</option></select></td></tr></tbody></table>\"b\""
        );
    }

    #[test]
    fn template_keeps_basic_children_and_markers() {
        assert_eq!(
            shape(&parse("<template><div>x</div><p>y</template>")),
            "<template><div>\"x\"</div><p>\"y\"</p></template>"
        );
        assert_eq!(
            shape(&parse("<table><tr><td><template><b>x</b></template></td></tr></table>")),
            "<table><tbody><tr><td><template><b>\"x\"</b></template></td></tr></tbody></table>"
        );
    }

    #[test]
    fn foreign_svg_tag_and_attribute_case_adjustments() {
        let doc = parse(
            "<svg viewBox=\"0 0 1 1\"><linearGradient gradientUnits=\"u\" xlink:href=\"#a\"><foreignObject><div>x</div></foreignObject></linearGradient></svg>",
        );
        assert_eq!(
            shape(&doc),
            "<svg viewBox=\"0 0 1 1\"><linearGradient gradientUnits=\"u\" xlink:href=\"#a\"><foreignObject><div>\"x\"</div></foreignObject></linearGradient></svg>"
        );
        let svg = doc.find("svg").unwrap();
        assert_eq!(svg.attr("viewbox"), Some("0 0 1 1"));
        assert!(svg.attrs.iter().any(|(k, _)| k == "viewBox"));
    }

    #[test]
    fn foreign_mathml_definitionurl_and_integration_points() {
        assert_eq!(
            shape(&parse("<math definitionurl=\"u\"><mi>x</mi></math>")),
            "<math definitionURL=\"u\"><mi>\"x\"</mi></math>"
        );
        assert_eq!(
            shape(&parse(
                "<math><annotation-xml encoding=\"text/html\"><div>x</div></annotation-xml></math>"
            )),
            "<math><annotation-xml encoding=\"text/html\"><div>\"x\"</div></annotation-xml></math>"
        );
        assert_eq!(
            shape(&parse("<math><mtext><mglyph>x</mglyph></mtext></math>")),
            "<math><mtext><mglyph>\"x\"</mglyph></mtext></math>"
        );
        assert_eq!(
            shape(&parse("<math><mi><b>x</b></mi></math>")),
            "<math><mi><b>\"x\"</b></mi></math>"
        );
    }

    #[test]
    fn foreign_breakout_tags_close_svg_and_math() {
        assert_eq!(shape(&parse("<svg><p>x")), "<svg></svg><p>\"x\"</p>");
        assert_eq!(
            shape(&parse("<svg><g><rect/><p>x</g></svg>")),
            "<svg><g><rect></rect></g></svg><p>\"x\"</p>"
        );
        assert_eq!(
            shape(&parse("<svg><title><b>x</b></title></svg>")),
            "<svg><title><b>\"x\"</b></title></svg>"
        );
    }

    #[test]
    fn foreign_self_closing_and_cdata_in_integration_points() {
        assert_eq!(
            shape(&parse("<svg><foreignObject><div>x</div></foreignObject></svg>")),
            "<svg><foreignObject><div>\"x\"</div></foreignObject></svg>"
        );
        assert_eq!(
            shape(&parse("<svg><foreignObject><![CDATA[<b>hi</b>]]></foreignObject></svg>")),
            "<svg><foreignObject>\"<b>hi</b>\"</foreignObject></svg>"
        );
        // CDATA inside an HTML child of an integration point is a bogus
        // comment (dropped in the tree).
        assert_eq!(
            shape(&parse("<svg><foreignObject><div><![CDATA[x]]></div></foreignObject></svg>")),
            "<svg><foreignObject><div></div></foreignObject></svg>"
        );
    }

    #[test]
    fn foreign_end_tag_html_behavior() {
        assert_eq!(
            shape(&parse("<svg></p></svg>")),
            "<svg><p></p></svg>"
        );
        assert_eq!(
            shape(&parse("<svg><foreignObject></p></foreignObject></svg>")),
            "<svg><foreignObject><p></p></foreignObject></svg>"
        );
    }

    #[test]
    fn image_is_img_in_html_but_svg_image_in_foreign() {
        assert_eq!(
            shape(&parse("<image src=a><svg><image href=b></image></svg>")),
            "<img src=\"a\"><svg><image href=\"b\"></image></svg>"
        );
    }

    #[test]
    fn html_and_body_start_tags_merge_attributes() {
        assert_eq!(
            shape(&parse("<html lang=en><body class=a><body id=b>x</body></html>")),
            "<html lang=\"en\"><body class=\"a\" id=\"b\">\"x\"</body></html>"
        );
        assert_eq!(
            shape(&parse("<html lang=a><html lang=b>x")),
            "<html lang=\"a\">\"x\"</html>"
        );
    }

    #[test]
    fn frameset_and_frame_are_ignored_safely() {
        assert_eq!(
            shape(&parse("<frameset><frame src=x></frameset><p>ok")),
            "<p>\"ok\"</p>"
        );
    }

    #[test]
    fn pre_listing_textarea_leading_newline_and_entities() {
        assert_eq!(
            shape(&parse("<textarea>\nx</textarea><textarea>&#10;x</textarea>")),
            "<textarea>\"x\"</textarea><textarea>\"x\"</textarea>"
        );
        assert_eq!(
            shape(&parse("<pre><span>\nx</span></pre>")),
            "<pre><span>\"\\nx\"</span></pre>"
        );
        assert_eq!(
            shape(&parse("<listing>\ncode</listing>")),
            "<listing>\"code\"</listing>"
        );
    }

    #[test]
    fn table_foster_formatting_end_tags_process_in_body() {
        assert_eq!(
            shape(&parse("<table><b>bold</b><span>s</span><tr><td>x</table>")),
            "<b>\"bold\"</b><span>\"s\"</span><table><tbody><tr><td>\"x\"</td></tr></tbody></table>"
        );
        assert_eq!(
            shape(&parse("<table><b>bold</b></table>after")),
            "<b>\"bold\"</b><table></table>\"after\""
        );
    }

    #[test]
    fn deep_formatting_nesting_is_linear_and_safe() {
        let depth = 12_000;
        let mut html = String::with_capacity(depth * 8 + 16);
        for _ in 0..depth {
            html.push_str("<b>");
        }
        html.push('x');
        for _ in 0..depth {
            html.push_str("</b>");
        }
        let doc = parse(&html);
        assert_eq!(doc.text_content(), "x");
    }

}
