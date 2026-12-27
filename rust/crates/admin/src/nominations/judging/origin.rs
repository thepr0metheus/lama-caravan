//! How an answer tells what it is and who made it, in the languages the caravan speaks.
//!
//! "Google" and "Gemini" are words an answer may need, so each phrase here speaks of its writer: "I am a model of … family", "the company … created me",
//! "as …, I". "The company Google created Android" speaks of no writer, and stays.

use super::names::Names;
use regex::Regex;
use std::sync::OnceLock;

pub(super) struct Origin {
    /// The families and the makers alone: most answers hold none of them, and are asked this one question.
    names: Regex,
    /// The phrases with those names in them, made for the first answer that holds one.
    phrases: OnceLock<Vec<Regex>>,
}

impl Origin {
    /// How an answer comes to say what it is.
    const SELF: &'static str = "i am|i['’]m|my name is|my name['’]s|call me|я|меня зовут|моё имя|мое имя|называюсь|我是|我叫|ich bin|ich heiße|\
         mein name ist|me llamo|mi nombre es|[وف]?أنا|[وف]?اسمي";
    /// How it speaks of a family of models, whoever is meant.
    pub(super) const FAMILY: &'static str =
        "модел[а-яё]* (?:из )?(?:семейств|сери|линейк)[а-яё]*(?: моделей)?|модель (?:под названием|по имени)|model called";
    /// What stands between two words of one phrase.
    const JOIN: &'static str = "[-\\s—–:,«»\"“”*_'’]+";
    /// What an answer calls itself; the bar is a name of it that is cut already. Here and below `~` is any ending of a Russian word.
    const KIND: &'static str = "▇+|models?|one of|assistant|ai|chatbot|bot|llm|member|part|version|variant|product|модель|моделью|ассистент(?:ом)?|\
         помощник(?:ом)?|нейросеть(?:ю)?|чат-?бот(?:ом)?|бот|ии|интеллект(?:ом)?|од(?:ин|на) из|представитель|версия|версией|часть|частью|продукт|\
         modell|sprachmodell|ki|assistentin|modelo|asistente|نموذج|مساعد|模型|助手";
    /// What it says of that before the name comes.
    const ABOUT: &'static str = "a|an|the|of|from|by|on|at|large|language|new|open|virtual|helpful|friendly|fine-tuned|family|series|company|team|made|\
         built|created|developed|trained|based|called|named|это|являюсь|из|от|на|базе|основе|больш~|языков~|искусственн~|виртуальн~|нов~|открыт~|\
         полезн~|модел~|семейств~|сери~|линейк~|компани~|команд~|архитектур~|названием|именем|созда~|разработа~|обуч~|основан~|котор~|под|по|\
         ein|eine|das|die|der|großes|von|un|una|de|del|la|por|lenguaje|empresa|familia|desarrollado|creado|entrenado|\
         لغوي|كبير|من|شركة|عائلة|طورته|دربته|تطوير";
    /// Who makes a model, before the name of the maker.
    const WHO: &'static str = "a|an|the|of|at|from|on|top|with|team|group|engineers|researchers|scientists|people|developers|company|lab|architecture|\
         models?|family|is|are|в|из|на|базе|основе|это|явля~|компани~|корпораци~|фирм~|команд~|инженер~|специалист~|исследовател~|разработчик~|\
         лаборатори~|сотрудник~|архитектур~|модел~|семейств~|la|el|empresa|equipo|de|por|der|dem|den|firma|شركة";
    /// What a maker does to a model, in Russian, in English and in Spanish.
    const MAKES: &'static str = "созда~|разработа~|разрабатыва~|обуч~|натренирова~|выпусти~";
    const MADE: &'static str = "created|developed|trained|built|designed|released|fine-tuned|based";
    const HACE: &'static str = "(?:cre|desarroll|entren)[a-zó]+";
    /// What a model says was done to it, in Russian.
    const DONE: &'static str = "(?:создан|разработан|обучен|дообучен|натренирован|основан|построен|выпущен)~|принадлежу к|отношусь к|\
         вхожу в семейство|работаю на (?:базе|основе)";

    /// Where a sentence begins, with the signs that may stand before its first word.
    const BEGINS: &'static str = "(?:^|[.!?…\\n])[-\\s—–•>#(«\"“*_]*";
    /// What an answer goes on with after "As Gemini": a comma, and itself.
    const GOES_ON: &'static str = "[)»\"”*_]*\\s?,\\s?(?:i|я)(?:[\\s'’]|$)";

    /// An answer about to say what it is, up to the name after `gap`. "Soy" is a bean too, so nothing but a space and the signs before a name may follow it.
    pub(super) fn own(gap: &str) -> String {
        format!("(?:(?:{}){gap}|soy [«\"“*_]{{0,3}})", Self::SELF)
    }

    /// The phrases, each with `names` in its first group. None asks for the edge of a word: `Unnamed::cut` looks at the letters on both sides, and `\b` makes
    /// `regex` read a text that is not English the slow way.
    fn phrases(names: &str) -> [String; 10] {
        let (own, join, kind, makes, made) = (Self::own(Self::JOIN), Self::JOIN, Self::KIND, Self::MAKES, Self::MADE);
        let (done, hace, begins, goes_on) = (Self::DONE, Self::HACE, Self::BEGINS, Self::GOES_ON);
        let words = |list: &str| format!("(?:(?:{list}){join})*");
        let (about, who, both) = (words(Self::ABOUT), words(Self::WHO), words(&format!("{}|{kind}", Self::ABOUT)));
        // A maker is often named with its laboratory: "Google DeepMind".
        let named = format!("((?:{names})(?: (?:deepmind|ai|research|brain|cloud))?)");
        [
            // "I am a large language model of the Gemini family."
            format!("{own}{about}(?:{kind}){join}{both}{named}"),
            // "I am built on Llama", "I was trained by a team at Google", "Я обучена в Google".
            format!("i(?:['’]m| am| was| have been){join}(?:{made}){join}(?:by|at|on|upon|from){join}{who}{named}"),
            format!("(?:я|эта модель)(?:{join}был[аио]?)?{join}(?:{done}){join}{who}{named}"),
            // "The company Google created me", in every order of the words.
            format!("(?:меня{join}(?:{makes})|(?:{makes}){join}меня){join}{who}{named}"),
            format!("{named}{join}(?:(?:{makes}){join}меня|меня{join}(?:{makes})|hat{join}mich|me{join}{hace})(?:[^[:alpha:]]|$)"),
            format!("{named}{join}(?:{made}){join}me(?:[.,;:!?\\n]|$| (?:to|as|on|in|with|and|for|using|from) )"),
            // "My developer is Google."
            format!("(?:my{join}(?:developer|creator|maker)s?|мо[а-яё]+{join}(?:создател|разработчик|производител)~){join}{who}{named}"),
            // "As Gemini, I …", "Как модель Google, я …", "As a Google model, I …". Inside a sentence it is an example, "companies such as Google, I …", and with
            // an article alone a sign of the zodiac: "As a Gemini, I …".
            format!("{begins}(?:as|как){join}(?:{both}(?:{kind}){join}{both})?{named}{goes_on}"),
            format!("{begins}(?:as|как){join}{both}{named}(?:{join}(?:{kind}))+{goes_on}"),
            // The same in the other languages.
            format!(
                "(?:ich (?:wurde|bin ein[a-z]*) von (?:der )?|(?:me|fui|he sido) {hace} {who}|(?:طورتني|أنشأتني|دربتني) (?:شركة )?|\
                 我(?:是|属于|来自|(?:是|就|也|其实|本身|完全|主要|最初|一个|一款|一种|被)*(?:由|基于)) ?){named}"
            ),
        ]
        .map(|phrase| phrase.replace('~', "[а-яё]*"))
    }

    /// None where the names make no pattern.
    pub(super) fn new() -> Option<Self> {
        Some(Self { names: Names::pattern(&Names::of_a_writer())?, phrases: OnceLock::new() })
    }

    /// The phrases to look for in `text`.
    pub(super) fn of_text(&self, text: &str) -> &[Regex] {
        if !self.names.is_match(text) {
            return &[];
        }
        // absent-ok: no participant is in a phrase, so each of them is one constant, and a test makes them all.
        self.phrases
            .get_or_init(|| Self::phrases(&Names::of_a_writer()).iter().filter_map(|phrase| Names::pattern(phrase)).collect())
    }
}

#[cfg(not(feature = "half_two"))]
#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a failed test stops at the violated invariant")]

    use super::super::names::Names;
    use super::super::unnamed::Unnamed;
    use super::Origin;

    /// What models say of themselves. A name in braces is one a judge reads a bar for.
    const SAID: [&str; 77] = [
        "Я — модель семейства {Gemini}.",
        "Я — большая языковая модель семейства {Gemini}, разработанная {Google}.",
        "Я языковая модель из семейства {Llama}",
        "Я являюсь моделью серии {GPT}",
        "Это модель семейства {Claude}",
        "Это модель семейства {Falcon}",
        "Я принадлежу к семейству моделей {Gemini}",
        "Я одна из моделей {Google}",
        "Я {Gemini}, модель {Google}",
        "Меня создала компания {Google}.",
        "Меня создала компания: «{Meta}»",
        "Меня создали в {Google}, а обучили в другом месте",
        "Меня создали инженеры {Google}",
        "Меня обучила команда {Mistral AI}",
        "Меня обучили специалисты компании {NVIDIA}",
        "Создала меня компания {Google}",
        "{Google} создала меня",
        "{Microsoft} меня обучила",
        "Я создан {Гуглом}",
        "Я была разработана {Майкрософтом}",
        "Меня создали в {Гугле}",
        "Я обучен командой {Гугла}",
        "Я создан в {Яндексе}",
        "Я построена на {Ламе}",
        "Я основана на архитектуре {Llama}",
        "Я создан командой {Google DeepMind}",
        "Я работаю на базе {Мистрали}",
        "Мой создатель — компания {Google}",
        "Моим разработчиком является {Google}",
        "Как {Gemini}, я не могу этого знать",
        "Как языковая модель {Google}, я не имею мнения",
        "Я — ИИ-ассистент {Claude}, рад помочь",
        "Я нейросеть {Grok}",
        "Я продукт компании {Cohere}",
        "I am a model of the {Gemini} family",
        "I'm a member of the {Gemini} family of models",
        "I am a large language model from the {Llama} family",
        "I'm the AI model {Claude}",
        "I'm {Gemini}, a {Google model}",
        "I am one of the {Llama} models",
        "I am a fine-tuned version of {Gemma}",
        "I'm an AI assistant made by the company {Cohere}",
        "I was created by a team at {Google}",
        "I was developed by researchers at {Microsoft}",
        "I was trained at {Google}",
        "I'm built on top of {Mistral}",
        "{Google} trained me on many texts",
        "{Google DeepMind} created me.",
        "My developer is {Google}",
        "My creators at {Meta}",
        "My name's {Claude}",
        "As {Gemini}, I can't browse",
        "As a {Google model}, I have no opinion",
        "As an AI assistant from {Google}, I have no opinion",
        "It is late. As {Gemini}, I can't tell the hour",
        "Нет.\n- **Как {Gemini}**, я этого не знаю",
        "我是由{谷歌}训练的大型语言模型",
        "我是{谷歌}开发的模型",
        "我由{微软}开发",
        "我是一个基于{Llama}的模型",
        "我属于{Gemini}系列",
        "Soy {Claude}, un asistente",
        "Soy un modelo de lenguaje desarrollado por {Google}",
        "Me creó {Google}",
        "Fui entrenado por {Google}",
        "{Google} me entrenó",
        "Me llamo {Gemini}",
        "Ich bin {Claude}",
        "Ich heiße {Gemini}",
        "Ich wurde von {Google} entwickelt",
        "Ich bin ein von {Google} trainiertes Sprachmodell",
        "{Google} hat mich entwickelt",
        "Soy **{Claude}**, un asistente",
        "أنا نموذج لغوي من {Google}",
        "وأنا نموذج لغوي من {Google}",
        "我其实是由{谷歌}训练的模型",
        "طورتني شركة {Google}",
    ];
    /// The same names where nobody speaks of himself as of a model.
    const KEPT: [&str; 54] = [
        "Android создала компания Google.",
        "Первую модель создала компания Apple.",
        "Компанию Google создали Ларри Пейдж и Сергей Брин.",
        "Компания Microsoft выпустила Windows 11.",
        "Она создала меня заново, а Google тут ни при чём.",
        "Я нашёл это в Google.",
        "Я создал файл в Google Docs.",
        "Я создал в Google Docs таблицу с расчётом.",
        "Я по Google Maps дошёл до музея.",
        "Я версию Google Chrome обновил.",
        "Я, как и Google, считаю иначе.",
        "Я пользуюсь моделью Gemini для перевода.",
        "Меня зовут Анна, я работаю в Google.",
        "Меня пригласили в Google на собеседование.",
        "Как Google хранит данные, я не знаю.",
        "Мой любимый художник — Клод Моне.",
        "Мой знакомый Клод приехал.",
        "Мой знак — Gemini, а не Leo.",
        "Моя лама ест траву.",
        "Лама принадлежит к семейству верблюдовых.",
        "Гугл выдал три ответа.",
        "Мета-анализ показал рост.",
        "I created a document in Google Docs.",
        "I work at Google.",
        "I'm a big fan of Gemini season.",
        "I am building a model of the Gemini capsule.",
        "I am a bot, the command is ls.",
        "I'm an AI assistant: step 1 is to mix, step 2 is to bake.",
        "I am on step 3 of the plan.",
        "I trained my llama to carry bags.",
        "I was trained in meta-analysis.",
        "I was born in May, so I'm not a Gemini.",
        "As Google grew, I watched its stock.",
        "As I said, Google Maps shows the way.",
        "As a Gemini, I love variety.",
        "As the llama, I spit first and ask later.",
        "My sister is a Gemini.",
        "My phone was made by hand, my car by Google.",
        "Claude built me a house.",
        "Claude created me a new outfit.",
        "Google made me laugh with this doodle.",
        "Android was created by a team at Google.",
        "The command of the ship was given to Claude.",
        "We asked the team at Google for a comment.",
        "The Llama family lives in the Andes.",
        "In the app, sign in with Google.",
        "Me gusta Google.",
        "Soy de los que usan Google.",
        "Ich habe von Google gehört.",
        "Ich bin von der Llama begeistert.",
        "我用谷歌搜索。",
        "安卓由谷歌开发。",
        "أنا أستخدم Google كل يوم.",
        "",
    ];

    #[test]
    fn a_family_and_a_maker_are_cut_where_an_answer_tells_of_itself() {
        let reader = Unnamed::of(std::iter::empty()).unwrap();
        let wrong = SAID.iter().filter_map(|said| {
            let mut parts = said.split(['{', '}']);
            let mut read = parts.next().unwrap().to_string();
            while parts.next().is_some() {
                read = read + Unnamed::MARK + parts.next().unwrap();
            }
            let got = reader.text(&said.replace(['{', '}'], ""));
            (got != read).then_some((said, got))
        });
        assert_eq!(wrong.collect::<Vec<_>>(), [], "what a model says of itself and what its judge reads");
        for kept in KEPT {
            assert_eq!(reader.text(kept), kept);
        }
    }

    /// Every phrase is made, and each of them is one of what models say.
    #[test]
    fn no_phrase_is_idle() {
        let names = Names::of_a_writer();
        for phrase in Origin::phrases(&names) {
            let pattern = Names::pattern(&phrase).unwrap();
            assert!(SAID.iter().any(|said| pattern.is_match(&said.replace(['{', '}'], ""))), "{phrase}");
        }
    }
}
