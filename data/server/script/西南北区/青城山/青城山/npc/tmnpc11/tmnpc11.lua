--description: 唐门耿子奇 40级任务 
--author: yuanlan	
--date: 2003/3/12
-- Update: Dan_Deng(2003-08-13)
Include ("\\script\\event\\springfestival08\\allbrother\\findnpctask.lua")
function main()
	if allbrother_0801_CheckIsDialog(7) == 1 then
		allbrother_0801_FindNpcTaskDialog(7)
		return 0;
	end
	UTask_tm = GetTask(2)
	if (UTask_tm == 40*256+20) then
		if (GetTaskTemp(4) == 31) then  --已经打败五只宠物
			Talk(7, "L40_step42", "Vãn bối là đệ tử Đường Môn, đã từng nghe qua Cảnh Tử Kỳ đại hiệp! ", "Đường Dã là ai?", "Là sư thúc của vãn bối.", "Hừ! Hắn không còn mặt mũi nào đến đây gặp ta, hay chẳng dám đến gặp ta? Lại phái một tên tiểu bối như ngươi đến làm gì?", "Tiền bối hiểu lầm rồi! Năm xưa sư thúc không phải thấy chết không cứu, mà là bổn môn vốn có môn quy, không được trị bệnh cho người ngoài nên thúc thúc mới bất đắc dĩ thôi! Đã nhiều năm nay ông cứ mãi ray rức trong lòng!", "Những duyên cớ này sao hắn không đích thân đến giải bày cùng ta?", "Tiền bối biết sư thúc vẫn còn hiểu lầm, e rằng vừa gặp mặt không kịp mở miệng thì.")
		else
			Talk(1,"","Mặc kệ ngươi là ai, chuyện gì thì cũng phải hạ gục 5 con gia súc của ta <color=Red>Sói xám, Mãnh hổ, Kim Tiền báo, Heo rừng, Gấu nâu <color> rồi mới nói!")
--			AddNote("在青城山西部找到耿子奇，需要先打败他的五只家畜才会被耿子奇理会。")
		end
	elseif (UTask_tm == 40*256+60) then
		if (HaveItem(43) == 1) and (HaveItem(44) == 1) and (HaveItem(45) == 1) and (HaveItem(46) == 1) and (HaveItem(47) == 1) then		--已经得到五种药材
			Talk(2, "", "Tiến bối, 5 loại này là thuốc chữa bệnh lạ, chỉ cần uống 3 lần là có thể chữa được bệnh!", " Tốt lắm! Con gái ta được cứu rồi! Đa tạ ngươi, càng đa tạ sư thúc của ngươi, ta đã hiểu lầm rồi!")
			DelItem(43)
			DelItem(44)
			DelItem(45)
			DelItem(46)
			DelItem(47)
			SetTask(2, 40*256+80)
			AddNote("Giao phương thuốc cho Cảnh Tử Kỳ, đã hóa giải thành công ân oán giữa ông ta và Đường Dã ")
			Msg2Player("Kiếm đủ 5 loại dược liệu đem cho Cảnh Tử Kỳ, đã hóa giải thành công ân oán giữa ông ta và sư thúc ")
		else
			Talk(3, "", "Ngươi quả thật có cách cứu con gái ta sao?", "Đường Dã sư thúc đã nói cho vãn bối phương thuốc này! Vãn bối đang tìm 5 loại dược liệu cần thiết để chữa bệnh lạ!", "Thật cám ơn ngươi! ")
		end
	elseif (UTask_tm >= 40*256+40) and (UTask_tm < 40*256+80) then					--尚未完成40级任务
		Talk(1,"","Ngươi quả thật có cách cứu con gái ta sao?")
	elseif (UTask_tm >= 40*256+80) and (UTask_tm < 70*256) then					--已经完成40级任务，尚未出师
		Talk(1,"","Ta đã trách lầm sư thúc ngươi, ta thật lấy làm hỗ thẹn!")
	else									--尚未完成40级任务（缺省对话）
		Talk(1,"","Điều mà ta đau lòng nhất trên đời là người bạn thân nhất của ta lại là kẻ vô tình vô nghĩa!")
	end
end;

function L40_step42()
	SetTask(2, 40*256+40)
	AddNote("Đánh bại 5 loại gia súc của Cảnh Tử Kỳ, biết con gái ông ta mắc căn bệnh kì quái, muốn tìm Đồng Dã sư thúc để nghĩ cách chữa trị ")
	Talk(4,"","Kỳ thực, ta giết hắn liệu có ích gì? Thê tử của ta cũng không thể sống lại được, vốn ta đã không còn hứng thú, chỉ mong được sống bên đứa con gái bé bỏng của ta. Nào ngờ, đứa con gái duy nhất cũng mắc phải chứng bệnh lạ như vậy. Nếu cả con gái cũng rời bỏ ta mà đi, ta sống trên đời còn có ý nghĩa gì!", "Tiền bối, đừng nôn nóng! Con gái của người nhất định được cứu!", "Còn có cách gì sao? Sư thúc của ngươi là thiên hạ đệ nhất thần y. Ngoài hắn, còn ai có thể cứu được con gái ta!", "Ta có cách! Để ta đi tìm Sư thúc!")
end;
