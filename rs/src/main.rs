use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Hint {
    Miss    = 0, // n: 含まれない
    Present = 1, // h: 位置違い
    Correct = 2, // j: 位置一致
}

fn get_words(filename: &str) -> Vec<String> {
    for path in &[filename.to_string(), format!("../python/{}", filename)] {
        if let Ok(content) = fs::read_to_string(path) {
            let words: Vec<String> = content.lines().map(String::from).filter(|s| !s.is_empty()).collect();
            if !words.is_empty() {
                return words;
            }
        }
    }
    panic!("Could not read {}. Run from the rs/ directory.", filename);
}

/// Wordle の判定: check(answer, guess) -> Vec<Hint>
fn check(ans: &[u8], choice: &[u8]) -> Vec<Hint> {
    let n = ans.len();
    let mut a = ans.to_vec();
    let mut result = vec![Hint::Miss; n];

    for i in 0..n {
        if a[i] == choice[i] {
            result[i] = Hint::Correct;
            a[i] = b'*';
        }
    }
    for i in 0..n {
        if a[i] != b'*' {
            if let Some(j) = a.iter().position(|&x| x == choice[i]) {
                result[i] = Hint::Present;
                a[j] = b'#';
            }
        }
    }
    result
}

fn encode(p: &[Hint]) -> u32 {
    p.iter().enumerate().fold(0u32, |acc, (i, &h)| {
        acc + (h as u32) * 3u32.pow(i as u32)
    })
}

/// pattern 行列。data はフラット row-major 配列。
/// data[guess * ans_count + ans] = encode(check(answers[ans], total[guess]))
struct PatternMatrix {
    data: Vec<u32>,
    total_count: usize,
    ans_count: usize,
    word_len: usize,
}

impl PatternMatrix {
    fn build(total: &[String], answers: &[String]) -> Self {
        let word_len = total[0].len();
        let total_count = total.len();
        let ans_count = answers.len();
        let ans_bytes: Vec<Vec<u8>> = answers.iter().map(|w| w.bytes().collect()).collect();
        let total_bytes: Vec<Vec<u8>> = total.iter().map(|w| w.bytes().collect()).collect();

        let mut data = Vec::with_capacity(total_count * ans_count);
        for guess in &total_bytes {
            for ans in &ans_bytes {
                data.push(encode(&check(ans, guess)));
            }
        }
        PatternMatrix { data, total_count, ans_count, word_len }
    }

    fn row(&self, guess: usize) -> &[u32] {
        let start = guess * self.ans_count;
        &self.data[start..start + self.ans_count]
    }

    fn guess_count(&self) -> usize { self.total_count - self.ans_count }
    fn n_patterns(&self) -> usize { 3_usize.pow(self.word_len as u32) }
}

struct WordleSolver<'a> {
    matrix: &'a PatternMatrix,
    answers: HashSet<usize>,
    best_cache: Option<usize>,
}

impl<'a> WordleSolver<'a> {
    fn new(matrix: &'a PatternMatrix) -> Self {
        WordleSolver {
            matrix,
            answers: (0..matrix.ans_count).collect(),
            best_cache: None,
        }
    }

    fn filter(&mut self, choice: usize, result: &[Hint]) {
        self.best_cache = None;
        let encoded = encode(result);
        let row = self.matrix.row(choice);
        self.answers.retain(|&ans| row[ans] == encoded);
    }

    fn word_potential(&self, word: usize) -> f64 {
        let mut counts = vec![0u32; self.matrix.n_patterns()];
        let row = self.matrix.row(word);
        for &i in &self.answers {
            counts[row[i] as usize] += 1;
        }
        let total = self.matrix.total_count as f64;
        counts.iter().filter(|&&c| c > 0).fold(0.0f64, |acc, &c| {
            let p = c as f64 / total;
            acc + p * (1.0 / p).log2()
        })
    }

    fn get_best_word(&mut self) -> usize {
        let guess_count = self.matrix.guess_count();
        let total_count = self.matrix.total_count;
        if self.answers.len() == 1 {
            let ans = *self.answers.iter().next().unwrap();
            let best = guess_count + ans;
            self.best_cache = Some(best);
            return best;
        }
        let mut best_word = 0;
        let mut best_potential = f64::NEG_INFINITY;
        for guess in 0..total_count {
            let potential = self.word_potential(guess);
            let is_answer = guess >= guess_count && self.answers.contains(&(guess - guess_count));
            if potential > best_potential || (potential == best_potential && is_answer) {
                best_word = guess;
                best_potential = potential;
            }
        }
        self.best_cache = Some(best_word);
        best_word
    }

    fn best(&mut self) -> usize {
        if let Some(b) = self.best_cache { b } else { self.get_best_word() }
    }
}

fn bold_green(s: &str) -> String {
    format!("\x1b[1m\x1b[32m{}\x1b[0m", s)
}

fn hint_char(h: Hint, c: char) -> String {
    let esc = match h {
        Hint::Correct => "\x1b[1m\x1b[32m",
        Hint::Present => "\x1b[1m\x1b[33m",
        Hint::Miss    => "\x1b[37m",
    };
    format!("{}{}\x1b[0m", esc, c)
}

/// "nhj..." 形式の文字列を Vec<Hint> に変換
fn parse_result(s: &str) -> Vec<Hint> {
    s.chars().map(|c| match c {
        'j' => Hint::Correct,
        'h' => Hint::Present,
        _   => Hint::Miss,
    }).collect()
}

fn readline() -> String {
    let mut s = String::new();
    io::stdin().read_line(&mut s).unwrap();
    s.trim().to_string()
}

fn dialogue(matrix: &PatternMatrix, total: &[String], answers: &[String]) {
    let total_set: HashSet<&str> = total.iter().map(String::as_str).collect();
    let word_len = matrix.word_len;
    let all_correct = vec![Hint::Correct; word_len];
    let mut solver = WordleSolver::new(matrix);

    println!("== Wordle Solver ==");
    print!("Computing best first word... ");
    io::stdout().flush().unwrap();
    let mut best = total[solver.best()].clone();
    println!("{}", bold_green(best.trim()));
    println!("n=含まれない  h=位置違い  j=位置一致");
    println!();

    for turn in 1.. {
        let n = solver.answers.len();
        if n < 30 {
            let mut list: Vec<&str> = solver.answers.iter().map(|&i| answers[i].trim()).collect();
            list.sort_unstable();
            println!("Candidates ({}): {}", n, list.join(" "));
        } else {
            println!("Candidates: {}", n);
        }
        println!("Best: {}", bold_green(best.trim()));

        let word = loop {
            print!("Turn {} word (Enter={}): ", turn, best.trim());
            io::stdout().flush().unwrap();
            let input = readline();
            if input.is_empty() {
                break best.clone();
            }
            let padded = format!("{:<width$}", input, width = word_len);
            if total_set.contains(padded.as_str()) {
                break padded;
            }
            println!("  '{}' is not in the word list.", input);
        };

        let result = loop {
            print!("  result ({} chars, n/h/j): ", word_len);
            io::stdout().flush().unwrap();
            let input = readline();
            if input.len() == word_len && input.chars().all(|c| "nhj".contains(c)) {
                break parse_result(&input);
            }
            println!("  Use n/h/j for each of {} positions.", word_len);
        };

        let colored: String = word.chars().zip(result.iter().copied())
            .map(|(c, h)| hint_char(h, c))
            .collect();
        println!("  -> {}", colored);

        if result == all_correct {
            println!();
            println!("{}", bold_green(&format!(
                "Solved in {} turn{}!", turn, if turn == 1 { "" } else { "s" }
            )));
            return;
        }

        let word_idx = total.iter().position(|w| w == &word).unwrap();
        solver.filter(word_idx, &result);

        if solver.answers.is_empty() {
            println!("No candidates remain. Check your input.");
            return;
        }

        print!("Computing next best... ");
        io::stdout().flush().unwrap();
        best = total[solver.best()].clone();
        println!("{}", bold_green(best.trim()));
        println!();
    }
}

fn main() {
    let answers_raw = get_words("v_answer.txt");
    let guesses_raw = get_words("v_guess.txt");
    let word_len = answers_raw[0].len();
    let answers: Vec<String> = answers_raw.into_iter().filter(|w| w.len() == word_len).collect();
    let guesses: Vec<String> = guesses_raw.into_iter().filter(|w| w.len() == word_len).collect();
    let total: Vec<String> = guesses.into_iter().chain(answers.iter().cloned()).collect();
    let matrix = PatternMatrix::build(&total, &answers);

    loop {
        dialogue(&matrix, &total, &answers);
        println!();
        print!("Play again? (y/n): ");
        io::stdout().flush().unwrap();
        if readline() != "y" {
            break;
        }
        println!();
    }
}
