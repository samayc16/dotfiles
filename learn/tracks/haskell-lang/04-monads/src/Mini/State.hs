-- | Stage 4 · State from scratch.
module Mini.State
  ( State (..), get, put, modify, gets, evalState, execState
  ) where

newtype State s a = State {runState :: s -> (a, s)}

instance Functor (State s) where
  fmap f m = undefined

instance Applicative (State s) where
  pure a = undefined
  mf <*> ma = undefined

instance Monad (State s) where
  m >>= k = undefined

get :: State s s
get = undefined

put :: s -> State s ()
put s = undefined

modify :: (s -> s) -> State s ()
modify f = undefined

gets :: (s -> a) -> State s a
gets f = undefined

evalState :: State s a -> s -> a
evalState m s = undefined

execState :: State s a -> s -> s
execState m s = undefined
