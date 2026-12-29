//! Bounded, in-memory diagnostics. Never record user or assistant text.
use std::collections::VecDeque;
const LIMIT:usize=100;
#[derive(Default)]
pub struct Activity { entries:VecDeque<String> }
impl Activity {
    pub fn push(&mut self,message:impl Into<String>){
        if self.entries.len()==LIMIT{self.entries.pop_front();}
        self.entries.push_back(message.into());
    }
    pub fn snapshot(&self)->Vec<String>{self.entries.iter().rev().cloned().collect()}
    pub fn clear(&mut self){self.entries.clear();}
}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn newest_first(){let mut a=Activity::default();a.push("one");a.push("two");assert_eq!(a.snapshot(),vec!["two","one"]);}
    #[test] fn bounded(){let mut a=Activity::default();for i in 0..150{a.push(i.to_string());}let s=a.snapshot();assert_eq!(s.len(),100);assert_eq!(s[99],"50");}
    #[test] fn clear(){let mut a=Activity::default();a.push("one");a.clear();assert!(a.snapshot().is_empty());}
}
