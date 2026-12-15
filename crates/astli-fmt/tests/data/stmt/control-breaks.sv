// A loop without begin/end can have its own indented control statement.
module datapath;
  assign take = (ready ?
    next_word == '1 :
    previous_word == '1);
  assign delayed = enable ? word :
        fallback;
  assign ready_to_write = w_dp_valid_i
      & ((buffer_out_valid_i & mask_out) == mask_out) & (buffer_out_valid_i != '0);
  always_comb begin
    for(int b=0;b<Width;b++)
      if (b >= offset &&
          b - offset < Limit)
        data[b] = in[b-offset];
    foreach(a[i])
      for(int j=0;j<N;j++)
        result += a[i][j];
    while (busy)
      tick();
    do
      tick();
    while (busy);
    repeat (3) tick();
  end
endmodule
