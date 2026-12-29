# case: sh-heredoc
name=world
cat <<EOF
hello $name
sum $((1+2))
EOF
cat <<'EOF'
no $expand here \n
EOF
cat <<-EOF
	tab stripped
EOF
cat <<< "here-string $name"
