module Mini.State (State (..), get, put, modify, gets, evalState, execState) where

newtype State s a = State { runState :: s -> (a, s) }

instance Functor (State s) where
  fmap f (State g) = State $ \s -> let (a, s') = g s in (f a, s')

instance Applicative (State s) where
  pure a = State $ \s -> (a, s)
  State sf <*> State sa = State $ \s0 ->
    let (f, s1) = sf s0
        (a, s2) = sa s1
     in (f a, s2)

instance Monad (State s) where
  State g >>= k = State $ \s0 -> let (a, s1) = g s0 in runState (k a) s1

get :: State s s
get = State $ \s -> (s, s)

put :: s -> State s ()
put s = State $ const ((), s)

modify :: (s -> s) -> State s ()
modify f = State $ \s -> ((), f s)

gets :: (s -> a) -> State s a
gets f = fmap f get

evalState :: State s a -> s -> a
evalState m = fst . runState m

execState :: State s a -> s -> s
execState m = snd . runState m
