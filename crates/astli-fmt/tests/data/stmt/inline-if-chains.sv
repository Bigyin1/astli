(* astli_fmt_regions *)
module priorities;
  // Queue pointers
    always_ff @(posedge clk) begin
      if (~rst_n) req_aval_ptr<='0;
      else if (core_req & core_req_ack) req_aval_ptr<=req_aval_ptr+1'b1;

      (* astli_fmt_skip *)
      if ((          awvalid & awready) |
          (force_i & wvalid  & wready )) begin
        ptr<=ptr+1;
      end
    end

  always_comb begin
    if (reset_i) data_q<='0;
    else if (enable_i) long_register_q<=data_d;
    else fallback=data_d;
    if (first) a=1;
    if (second) long_name=2;

    if (a) x=1; else if (large) value<=2; else if (write) a+=3; else b|=4;
    if (enable) begin
      x=1;
      count+=1;
    end else begin
      sticky_flags|=mask;
      word>>>=1;
    end

    if (b) begin
      a=1;
    end
    if (stop) begin
      a_very_long=2;
    end else if (a) counter=0; else other=1;

    if (a) x=1;
    else if (b)
      y=1;
    else if (c) report();
    else if (d) longer=2;
    else z=2;

    if (flag) a = 1;
    else if (really_long_input_data_ready && !request_blocked && !transaction_has_completed_this_cycle) a = 2;
    else if (busy) b = 3;
    else c = 4;

    if ((          awvalid & awready) |
        (force_i & wvalid  & wready )) begin
      if (a) v=1; // first
      else if (b) long_v=2; // second
      else z=0;
    end
  end
endmodule
