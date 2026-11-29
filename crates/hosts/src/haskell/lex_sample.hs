{-# LANGUAGE OverloadedStrings #-}
-- | Module doc, a Haddock comment.
module Greet.Core (greet, Color (..)) where

import Data.List (sort)

-- A line comment.
{- A block
comment, {- nested -} still one -}

-- | Builds the greeting.
greet :: Int -> String
greet person n = "Hello\nworld, " ++ show n ++ "\"quoted\""
  where helper y = y

{-| A color. -}
data Color = Red | Green { fieldOne :: Int, fieldTwo :: String }
newtype Wrap = Wrap { unWrap :: Int }
type Alias = Int

{-^ A trailing doc. -}
class Shape a where
  area :: a -> Int

instance Shape Int where
  area side = side

(<+>) :: Int -> Int -> Int
a <+> b = a + b --> not a comment, an operator

main = do
  let quiet = 'q'
      nl = '\n'
  print quiet
