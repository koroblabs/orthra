module Main exposing (main, Model)

{-| Module doc.

@docs main, Model
-}

import Html exposing (Html, div, text)

-- A line comment.
{- block {- nested -} still a block -}

{-| Doc for Model. -}
type alias Model =
    { count : Int
    , userName : String
    }

type Msg
    = Increment
    | SetName String

port sendMessage : String -> Cmd msg

update : Msg -> Model -> Model
update msg model =
    case msg of
        Increment ->
            { model | count = model.count + 1 }

        SetName newName ->
            let
                helper x = x
                ( a, b ) = ( 1, 2 )
            in
            { model | userName = "Hello\nworld \u{1F600}" }

view : Model -> Html Msg
view model =
    div [] [ text """triple quoted""", text 'c', text "tab\there" ]
