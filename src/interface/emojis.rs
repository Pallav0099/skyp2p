use rand::seq::SliceRandom;

/// A category of Japanese kaomoji
pub struct KaomojiCategory {
    pub name: &'static str,
    pub label: &'static str,
    pub entries: &'static [&'static str],
}

pub const CATEGORIES: &[KaomojiCategory] = &[
    KaomojiCategory {
        name: "joy",
        label: "Joy ☆",
        entries: &[
            "(* ^ ω ^)",
            "(´ ∀ ` *)",
            "(o^▽^o)",
            "(⌒▽⌒)☆",
            "ヽ(・∀・)ﾉ",
            "(o´▽`o)",
            "(*´▽`*)",
            "(≧◡≦)",
            "(＾▽＾)",
            "＼(≧▽≦)／",
            "(✧ω✧)",
            "(*°▽°*)",
            "╰(▔∀▔)╯",
            "(─‿‿─)",
            "ヽ(o^ ^o)ﾉ",
            "(☆▽☆)",
        ],
    },
    KaomojiCategory {
        name: "love",
        label: "Love ♡",
        entries: &[
            "(♡μ_μ)",
            "(*^^*)♡",
            "(♡-_-♡)",
            "ヽ(♡‿♡)ノ",
            "(´｡• ᵕ •｡`) ♡",
            "(´ ω `♡)",
            "♡( ◡‿◡ )",
            "(◕‿◕)♡",
            "(♡°▽°♡)",
            "(´• ω •`) ♡",
            "╰(*´︶`*)╯♡",
            "(*˘︶˘*).｡.:*♡",
            "(⌒▽⌒)♡",
            "(≧◡≦) ♡",
            "(˘⌣˘)♡(˘⌣˘ )",
        ],
    },
    KaomojiCategory {
        name: "anger",
        label: "Anger ╬",
        entries: &[
            "(＃`Д´)",
            "(`皿´＃)",
            "( ` ω ´ )",
            "ヽ( `д´*)ノ",
            "(・`ω´・)",
            "凸(`△´＃)",
            "ψ( ` ∇ ´ )ψ",
            "(╬`益´)",
            "(ノ°益°)ノ",
            "٩(╬ʘ益ʘ╬)۶",
            "ヽ(‵﹏´)ノ",
            "(凸ಠ益ಠ)凸",
        ],
    },
    KaomojiCategory {
        name: "sad",
        label: "Sadness ;_;",
        entries: &[
            "(ノ_<。)",
            "(´-ω-`)",
            "(μ_μ)",
            "(ﾉД`)",
            "(-ω-、)",
            "( ; ω ; )",
            "(╥ω╥)",
            "(╥_╥)",
            "(T_T)",
            "(>_<)",
            "(ಥ﹏ಥ)",
            "｡ﾟ(｡ﾉωヽ｡)ﾟ｡",
            "(つω`｡)",
            "(｡T ω T｡)",
            "o(〒﹏〒)o",
        ],
    },
    KaomojiCategory {
        name: "embarrass",
        label: "Embarrass //",
        entries: &[
            "(⌒_⌒;)",
            "(o^ ^o)",
            "(*/ω＼)",
            "(*ﾉωﾉ)",
            "(*μ_μ)",
            "(//▽//)",
            "(//ω//)",
            "(*ﾉ▽ﾉ)",
            "(￣▽￣*)ゞ",
            "(⁄ ⁄•⁄ω⁄•⁄ ⁄)",
            "( 〃▽〃)",
            "(/▿＼ )",
        ],
    },
    KaomojiCategory {
        name: "shrug",
        label: "Shrug ┐┌",
        entries: &[
            r"¯\_(ツ)_/¯",
            "ヽ(ー_ー )ノ",
            "┐(￣ヘ￣)┌",
            "╮(￣_￣)╭",
            "ヽ(ˇヘˇ)ノ",
            "┐(￣～￣)┌",
            "╮(￣～￣)╭",
            "┐( ´ д ` )┌",
            "┐(￣∀￣)┌",
            "ᕕ( ᐛ )ᕗ",
            "┐(シ)┌",
        ],
    },
    KaomojiCategory {
        name: "surprise",
        label: "Surprise Σ",
        entries: &[
            "w(°ｏ°)w",
            "ヽ(°〇°)ﾉ",
            "Σ(O_O)",
            "Σ(°ロ°)",
            "(⊙_⊙)",
            "(o_O)",
            "(O_O;)",
            "(°ロ°) !",
            "Σ(□_□)",
            "∑(O_O;)",
            "( : ౦ ‸ ౦ : )",
        ],
    },
    KaomojiCategory {
        name: "cat",
        label: "Cat =^..^=",
        entries: &[
            "(=^･ω･^=)",
            "(=^･ｪ･^=)",
            "( =ω=)..nyaa",
            "(=`ω´=)",
            "(=^‥^=)",
            "(=⌒‿‿⌒=)",
            "(=^ ◡ ^=)",
            "(＾• ω •＾)",
            "ฅ(•ㅅ•❀)ฅ",
            "ฅ(• ɪ •)ฅ",
            "(^◕ᴥ◕^)",
            "( Φ ω Φ )",
        ],
    },
    KaomojiCategory {
        name: "bear",
        label: "Bear ʕ·ᴥ·ʔ",
        entries: &[
            "ʕ •ᴥ• ʔ",
            "ʕ ᵔᴥᵔ ʔ",
            "ʕ •̀ ω •́ ʔ",
            "( ´(ｴ)ˋ )",
            "(*￣(ｴ)￣*)",
            "ヽ(￣(ｴ)￣)ﾉ",
            "⊂(￣(ｴ)￣)⊃",
            "ʕಠᴥಠʔ",
        ],
    },
    KaomojiCategory {
        name: "dog",
        label: "Dog U·ᴥ·U",
        entries: &[
            "∪＾ェ＾∪",
            "∪･ω･∪",
            "∪￣-￣∪",
            "Ｕ^皿^Ｕ",
            "V●ᴥ●V",
            "U・ᴥ・U",
            "U^ｪ^U",
        ],
    },
    KaomojiCategory {
        name: "rabbit",
        label: "Rabbit ／(^ x ^)＼",
        entries: &[
            "／(≧ x ≦)＼",
            "／(･ × ･)＼",
            "／(^ x ^)＼",
            "／(=･ x ･=)＼",
            "／(˃ᆺ˂)＼",
            "૮₍ ˶• ༝ •˶ ₎ა",
        ],
    },
    KaomojiCategory {
        name: "hug",
        label: "Hug ⊃━⊂",
        entries: &[
            "(づ￣ ³￣)づ",
            "(つ≧▽≦)つ",
            "(つ✧ω✧)つ",
            "(づ ◕‿◕ )づ",
            "(⊃｡•́‿•̀｡)⊃",
            "(っಠ‿ಠ)っ",
            "(づ◡﹏◡)づ",
            "⊂(´• ω •`⊂)",
            "⊂(￣▽￣)⊃",
            "(っ ᵔ◡ᵔ)っ",
            "(っ╹ᆺ╹)っ",
        ],
    },
    KaomojiCategory {
        name: "wave",
        label: "Wave ﾉ",
        entries: &[
            "(*・ω・)ﾉ",
            "(￣▽￣)ノ",
            "(°▽°)/",
            "( ´ ∀ ` )ﾉ",
            "(´• ω •`)ﾉ",
            "ヾ(*'▽'*)",
            "( ´ ▽ ` )ﾉ",
            "ヾ(・ω・)",
            "(o´ω`o)ﾉ",
            "(⌒ω⌒)ﾉ",
            "(≧▽≦)/",
            "(￣▽￣)/",
        ],
    },
    KaomojiCategory {
        name: "wink",
        label: "Wink ^~",
        entries: &[
            "(^_~)",
            "(^_-)≡☆",
            "(^ω~)",
            "(>ω^)",
            "(^_-)",
            "(^_<)〜☆",
            "(^.~)☆",
            "(｡•̀ᴗ-)✧",
            "(>ᴗ•)☆",
            "(>ᴗ•)",
        ],
    },
    KaomojiCategory {
        name: "lenny",
        label: "Lenny ( ͡°..͡°)",
        entries: &[
            "( ͡° ͜ʖ ͡°)",
            "( ͡° ʖ̯ ͡°)",
            "( ͡ᵔ ͜ʖ ͡ᵔ)",
            "( ͡• ͜ʖ ͡• )",
            "( ･ิ ͜ʖ ･ิ)",
            "(≖ ͜ʖ≖)",
            "(ʘ ͜ʖ ʘ)",
        ],
    },
    KaomojiCategory {
        name: "tableflip",
        label: "Tableflip ┻━┻",
        entries: &[
            "(╯°益°)╯彡┻━┻",
            "( ╯°□°)╯ ┻━━┻",
            "┬─┬ノ( º _ ºノ)",
            "(╮°-°)╮┳━━┳",
            "(ノ°益°)ノ",
        ],
    },
    KaomojiCategory {
        name: "magic",
        label: "Magic ★",
        entries: &[
            "(ﾉ≧∀≦)ﾉ ‥…━━━★",
            "(ﾉ>ω<)ﾉ :｡･:*:･ﾟ'★,｡･:*:･ﾟ'☆",
            "(ノ°∀°)ノ⌒･*:.｡. .｡.:*･゜ﾟ･*☆",
            "╰( ͡° ͜ʖ ͡° )つ──☆*:・ﾟ",
            "(⊃｡•́‿•̀｡)⊃━✿✿✿✿✿✿",
            "(∩` ﾛ ´)⊃━炎炎炎炎炎",
        ],
    },
    KaomojiCategory {
        name: "fight",
        label: "Fight ง",
        entries: &[
            "ヽ( ･∀･)ﾉ_θ彡☆Σ(ノ `Д´)ノ",
            "(*`0´)θ☆(メ°皿°)ﾉ",
            "(╬￣皿￣)=○＃(￣#)３￣)",
            "(((ง'ω')و三 ง'ω')ڡ≡",
            "(งಠ_ಠ)ง",
            "Q(`⌒´Q)",
        ],
    },
    KaomojiCategory {
        name: "sleep",
        label: "Sleep zzZ",
        entries: &[
            "[(－－)]..zzZ",
            "(－_－) zzZ",
            "(∪｡∪)｡｡｡zzZ",
            "(－ω－) zzZ",
            "(￣o￣) zzZ",
            "(( _ _ ))..zzzZZ",
            "(－.－)...zzz",
            "(x . x) ~~zzZ",
        ],
    },
    KaomojiCategory {
        name: "fear",
        label: "Fear !!!",
        entries: &[
            "(ノωヽ)",
            "(／。＼)",
            "(ﾉ_ヽ)",
            "(;;;*_*)",
            "＼(〇_ｏ)／",
            "Σ(°△°|||)︴",
            "{{ (>_<) }}",
            "＼(º □ º l|l)/",
            "(°□°;)",
            "Σ(°ロ°)!!!",
        ],
    },
    KaomojiCategory {
        name: "apologize",
        label: "Apologize m(_ _)m",
        entries: &[
            "m(_ _)m",
            "(シ_ _)シ",
            "m(. .)m",
            "<(_ _)>",
            "人(_ _*)",
            "(*_ _)人",
            "m(_ _;m)",
            "(m;_ _)m",
        ],
    },
    KaomojiCategory {
        name: "hide",
        label: "Hide |･ω･)",
        entries: &[
            "|･ω･)",
            "|ω･)ﾉ",
            "|_￣))",
            "|▽//)",
            "┬┴┬┴┤(･_├┬┴┬┴",
            "┬┴┬┴┤( ͡° ͜ʖ├┬┴┬┴",
            "|_・)",
            "|ʘ‿ʘ)╯",
        ],
    },
    KaomojiCategory {
        name: "write",
        label: "Writing φ",
        entries: &[
            "__φ(．．)",
            "( ￣ー￣)φ__",
            "__φ(。。)",
            "....φ(︶▽︶)φ....",
            "( . .)φ__",
            "___〆(・∀・)",
            "( ^▽^)ψ__",
        ],
    },
    KaomojiCategory {
        name: "music",
        label: "Music ♪",
        entries: &[
            "ヾ(´〇`)ﾉ♪♪",
            "ヽ(o´∀`)ﾉ♪♬",
            "(ﾉ≧∀≦)ﾉ♪",
            "♪└(￣-￣└))",
            "((┘￣ω￣)┘",
            "(￣▽￣)/♫•*¨*•.¸¸♪",
            "(~˘▽˘)~",
            "ヾ(⌐■_■)ノ♪",
            "♬♫♪◖(● o ●)◗♪♫♬",
        ],
    },
    KaomojiCategory {
        name: "food",
        label: "Food 旦~~",
        entries: &[
            "(っ˘ڡ˘ς)",
            "(　'ω')旦~~",
            "( ˘▽˘)っ♨",
            "( ・ω・)o-{{[〃]}}",
            "(*´ー`)旦 旦",
            "( ￣▽￣)[] []",
            "(￣﹃￣)",
        ],
    },
    KaomojiCategory {
        name: "run",
        label: "Run ε=ε=",
        entries: &[
            "☆ﾐ(o*･ω･)ﾉ",
            "C= C= C= C= C=┌(;・ω・)┘",
            "─=≡Σ((( つ＞＜)つ",
            "ε=ε=ε=ε=┌(;￣▽￣)┘",
            "ε===(っ≧ω≦)っ",
            "ヽ(￣д￣;)ノ=3=3=3",
        ],
    },
    KaomojiCategory {
        name: "friends",
        label: "Friends 人",
        entries: &[
            "ヾ(・ω・)メ(・ω・)ノ",
            "ヽ(∀° )人( °∀)ノ",
            "(*^ω^)八(⌒▽⌒)八(-‿‿- )",
            "(・ω・人・ω・)",
            "(((*°▽°*)八(*°▽°*)))",
            "(☞°ヮ°)☞ ☜(°ヮ°☜)",
        ],
    },
    KaomojiCategory {
        name: "doubt",
        label: "Doubt ¬_¬",
        entries: &[
            "(￢_￢)",
            "(→_→)",
            "(￢ ￢)",
            "(¬_¬ )",
            "(←_←)",
            "(¬‿¬ )",
            "(↼_↼)",
            "(⇀_⇀)",
            "(ᓀ ᓀ)",
            "(„¬ᴗ¬„)",
        ],
    },
    KaomojiCategory {
        name: "pain",
        label: "Pain x_x",
        entries: &[
            "~(>_<~)",
            "☆⌒(> _ <)",
            "(×_×)",
            "(x_x)",
            "(×_×)⌒☆",
            "(×﹏×)",
            "(＋_＋)",
            "[ ± _ ± ]",
            "_:(´ཀ`」 ∠):_",
        ],
    },
    KaomojiCategory {
        name: "special",
        label: "Special ★",
        entries: &[
            "٩(ˊ〇ˋ*)و",      // waking up
            "(￣^￣)ゞ",      // salute
            "(－‸ლ)",         // facepalm
            "(oT-T)尸",       // surrender
            "(⌐■_■)",         // glasses
            "(◕‿◕✿)",         // cute
            "ଘ(੭ˊᵕˋ)੭* ੈ✩‧₊˚", // angel
            "_(:3 」∠)_",     // lying down
        ],
    },
];

/// Get all category names for the menu
pub fn get_category_names() -> Vec<(&'static str, &'static str)> {
    CATEGORIES.iter().map(|c| (c.name, c.label)).collect()
}

/// Get a random kaomoji from a category
pub fn get_random_from_category(name: &str) -> Option<&'static str> {
    let cat = CATEGORIES.iter().find(|c| c.name == name)?;
    let mut rng = rand::thread_rng();
    cat.entries.choose(&mut rng).copied()
}

/// Get all entries for a category (for the modal browser)
pub fn get_category_entries(name: &str) -> Option<&'static [&'static str]> {
    CATEGORIES
        .iter()
        .find(|c| c.name == name)
        .map(|c| c.entries)
}

/// Total number of categories
pub fn category_count() -> usize {
    CATEGORIES.len()
}
