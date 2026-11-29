%%% @doc Module doc.
-module(greet).
-include("greet.hrl").
-include_lib("kernel/include/file.hrl").
-record(person, {name, age = 0 :: integer()}).
-define(MAX, 10).
-define(M(X), X + 1).
-type my_type() :: integer().
-opaque handle() :: reference().
-callback init(term()) -> ok.
-doc "Attribute doc.".
-spec greet(string()) -> ok.
%% @doc Greet.
%% @spec greet(string()) -> ok
%% @author Someone Else
% A short comment.
greet(Name) ->
    Msg = "Hello\n",
    Other = 'Quoted Atom',
    io:format("~s~n", [Name]),
    #person{name = Name}, ?MAX, foo:bar(Msg), atom_value, <<"permessage-deflate">>,
    {Other, "another string"}.
other(A, B) when A > B -> ok;
other(_, _) -> error.
round_trip_test() -> "Hello teh world".
